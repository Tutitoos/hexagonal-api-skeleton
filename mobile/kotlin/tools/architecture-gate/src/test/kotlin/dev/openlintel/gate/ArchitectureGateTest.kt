package dev.openlintel.gate

import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.MethodSource
import java.io.File
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** One planted violation. It must trip its rule and no other rule. */
class PlantedCase(
    val rule: String,
    val files: List<SourceFile>,
) {
    override fun toString(): String = rule
}

/** Code close to a rule that is allowed. It must produce no findings at all. */
class NearMissCase(
    val name: String,
    val files: List<SourceFile>,
) {
    override fun toString(): String = name
}

private fun file(
    path: String,
    text: String,
) = SourceFile(path, text)

private const val PACKAGE_CORE = "package dev.openlintel.todos.core\n\n"
private const val PACKAGE_INFRA = "package dev.openlintel.todos.infrastructure\n\n"
private const val PACKAGE_FEATURES = "package dev.openlintel.todos.features\n\n"
private const val PACKAGE_APP = "package dev.openlintel.todos.app\n\n"
private const val CORE_MAIN = "core/src/main/kotlin/dev/openlintel/todos/core"
private const val INFRA_MAIN = "infrastructure/src/main/kotlin/dev/openlintel/todos/infrastructure"
private const val FEATURES_MAIN = "features/src/main/kotlin/dev/openlintel/todos/features"
private const val APP_MAIN = "app/src/main/kotlin/dev/openlintel/todos/app"
private const val MANIFEST_NS = "xmlns:android=\"http://schemas.android.com/apk/res/android\""

private val plantedCases: List<PlantedCase> =
    listOf(
        PlantedCase(
            "core-build-android-free",
            listOf(file("core/build.gradle.kts", "plugins {\n    id(\"com.android.library\")\n}\n")),
        ),
        PlantedCase(
            "core-build-no-project-deps",
            listOf(
                file(
                    "core/build.gradle.kts",
                    "dependencies {\n    implementation(project(\":infrastructure\"))\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "features-no-infrastructure",
            listOf(
                file(
                    "features/build.gradle.kts",
                    "dependencies {\n    implementation(project(\":infrastructure\"))\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "only-app-depends-on-every-module",
            listOf(
                file(
                    "features/build.gradle.kts",
                    "dependencies {\n    implementation(project(\":app\"))\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "features-no-infrastructure",
            listOf(
                file(
                    "$FEATURES_MAIN/Leak.kt",
                    PACKAGE_FEATURES + "import dev.openlintel.todos.infrastructure.SystemClock\n",
                ),
            ),
        ),
        PlantedCase(
            "infrastructure-no-features",
            listOf(
                file(
                    "infrastructure/build.gradle.kts",
                    "dependencies {\n    implementation(project(\":features\"))\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "core-no-ambient-inputs",
            listOf(file("$CORE_MAIN/Stamp.kt", PACKAGE_CORE + "fun stamp() = java.time.Instant.now()\n")),
        ),
        PlantedCase(
            "core-no-ambient-inputs",
            listOf(
                file(
                    "$CORE_MAIN/Dispatch.kt",
                    PACKAGE_CORE + "val io = kotlinx.coroutines.Dispatchers.IO\n",
                ),
            ),
        ),
        PlantedCase(
            "core-import-allow-list",
            listOf(file("$CORE_MAIN/Leak.kt", PACKAGE_CORE + "import com.google.gson.Gson\n")),
        ),
        PlantedCase(
            "banned-concurrency",
            listOf(
                file(
                    "$FEATURES_MAIN/Work.kt",
                    PACKAGE_FEATURES + "fun start() {\n    GlobalScope.launch { }\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "no-run-blocking",
            listOf(file("$INFRA_MAIN/Blocking.kt", PACKAGE_INFRA + "fun load() = runBlocking { 1 }\n")),
        ),
        PlantedCase(
            "no-double-bang",
            listOf(
                file(
                    "$FEATURES_MAIN/Bang.kt",
                    PACKAGE_FEATURES + "fun size(text: String?) = text!!.length\n",
                ),
            ),
        ),
        PlantedCase(
            "logging-only-in-logger",
            listOf(
                file(
                    "$FEATURES_MAIN/Debug.kt",
                    PACKAGE_FEATURES + "fun trace() {\n    println(\"opened\")\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "shared-preferences-justified",
            listOf(
                file(
                    "$INFRA_MAIN/Prefs.kt",
                    PACKAGE_INFRA + "fun prefs(c: Context) = c.getSharedPreferences(\"app\", 0)\n",
                ),
            ),
        ),
        PlantedCase(
            "webview-js-justified",
            listOf(
                file(
                    "$FEATURES_MAIN/Web.kt",
                    PACKAGE_FEATURES + "fun enable(s: WebSettings) {\n    s.setJavaScriptEnabled(true)\n}\n",
                ),
            ),
        ),
        PlantedCase(
            "no-world-accessible-files",
            listOf(file("$INFRA_MAIN/Files.kt", PACKAGE_INFRA + "val mode = Context.MODE_WORLD_READABLE\n")),
        ),
        PlantedCase(
            "no-java-serialization",
            listOf(
                file(
                    "$INFRA_MAIN/Serial.kt",
                    PACKAGE_INFRA + "fun read(i: java.io.InputStream) = java.io.ObjectInputStream(i)\n",
                ),
            ),
        ),
        PlantedCase(
            "unchecked-cast-justified",
            listOf(
                file(
                    "$INFRA_MAIN/Cast.kt",
                    PACKAGE_INFRA + "@Suppress(\"UNCHECKED_CAST\")\n" +
                        "fun list(value: Any) = value as List<String>\n",
                ),
            ),
        ),
        PlantedCase(
            "no-cleartext-literal",
            listOf(
                file(
                    "$INFRA_MAIN/Endpoint.kt",
                    PACKAGE_INFRA + "const val BASE = \"http://api.example.com\"\n",
                ),
            ),
        ),
        PlantedCase(
            "no-trust-all",
            listOf(
                file(
                    "$INFRA_MAIN/Trust.kt",
                    PACKAGE_INFRA + "val verifier = HostnameVerifier { _, _ -> true }\n",
                ),
            ),
        ),
        PlantedCase(
            "no-vague-names",
            listOf(file("$FEATURES_MAIN/Utils.kt", PACKAGE_FEATURES + "fun tidy() = Unit\n")),
        ),
        PlantedCase(
            "build-config-only-in-composition",
            listOf(file("$APP_MAIN/MainActivity.kt", PACKAGE_APP + "val debug = BuildConfig.DEBUG\n")),
        ),
        PlantedCase(
            "composition-root-only",
            listOf(
                file(
                    "$APP_MAIN/MainActivity.kt",
                    PACKAGE_APP + "import dev.openlintel.todos.infrastructure.SystemClock\n",
                ),
            ),
        ),
        PlantedCase(
            "manifest-hardening",
            listOf(
                file(
                    "app/src/main/AndroidManifest.xml",
                    "<manifest $MANIFEST_NS>\n  <application android:allowBackup=\"true\">\n" +
                        "    <activity android:name=\".MainActivity\" android:exported=\"true\" />\n" +
                        "  </application>\n</manifest>\n",
                ),
            ),
        ),
        PlantedCase(
            "manifest-exported-main-activity-only",
            listOf(
                file(
                    "app/src/main/AndroidManifest.xml",
                    "<manifest $MANIFEST_NS>\n  <application>\n" +
                        "    <activity android:name=\".MainActivity\" android:exported=\"true\" />\n" +
                        "    <activity android:name=\".Settings\" android:exported=\"true\" />\n" +
                        "  </application>\n</manifest>\n",
                ),
            ),
        ),
    )

private val nearMisses: List<NearMissCase> =
    listOf(
        NearMissCase(
            "comments and strings are not code",
            listOf(
                file(
                    "$CORE_MAIN/Notes.kt",
                    PACKAGE_CORE + "// Instant.now() and Random are forbidden here\n" +
                        "val note = \"Dispatchers. println( !! Thread(\"\n/* GlobalScope and !! */\n",
                ),
            ),
        ),
        NearMissCase(
            "parsing a UUID is not generating one",
            listOf(
                file(
                    "$CORE_MAIN/Parse.kt",
                    PACKAGE_CORE + "import java.util.UUID\nval parsed = UUID.fromString(raw)\n",
                ),
            ),
        ),
        NearMissCase(
            "a parameter named random is not a random source",
            listOf(file("$CORE_MAIN/Pick.kt", PACKAGE_CORE + "fun pick(random: Boolean) = random\n")),
        ),
        NearMissCase(
            "core may import the allowed packages and its own",
            listOf(
                file(
                    "$CORE_MAIN/Values.kt",
                    PACKAGE_CORE + "import kotlin.time.Duration\nimport java.time.Instant\n" +
                        "import kotlinx.coroutines.CoroutineScope\n" +
                        "import dev.openlintel.todos.core.domain.Todo\n",
                ),
            ),
        ),
        NearMissCase(
            "a justified shared-preferences line",
            listOf(
                file(
                    "$INFRA_MAIN/Ui.kt",
                    PACKAGE_INFRA + "// justified: non-sensitive layout preference\n" +
                        "fun prefs(c: Context) = c.getSharedPreferences(\"ui\", 0)\n",
                ),
            ),
        ),
        NearMissCase(
            "the logger wrapper is the one place that logs",
            listOf(
                file(
                    "$INFRA_MAIN/logging/Logger.kt",
                    PACKAGE_INFRA + "import android.util.Log\nobject Logger {\n" +
                        "    fun warn(area: String) { Log.w(\"todos\", area) }\n}\n",
                ),
            ),
        ),
        NearMissCase(
            "tests may use http and runBlocking",
            listOf(
                file(
                    "infrastructure/src/test/kotlin/dev/openlintel/todos/infrastructure/EndpointTest.kt",
                    PACKAGE_INFRA + "val base = \"http://localhost:8080\"\nfun run() = runBlocking { 1 }\n",
                ),
            ),
        ),
        NearMissCase(
            "a debug overlay may allow the dev host",
            listOf(
                file(
                    "app/src/debug/res/xml/network_security_config.xml",
                    "<network-security-config>\n  <domain-config cleartextTrafficPermitted=\"true\">\n" +
                        "    <domain>10.0.2.2</domain>\n  </domain-config>\n</network-security-config>\n",
                ),
            ),
        ),
        NearMissCase(
            "the composition root may wire everything",
            listOf(
                file(
                    "$APP_MAIN/Composition.kt",
                    PACKAGE_APP + "import dev.openlintel.todos.features.TodosApp\n" +
                        "import dev.openlintel.todos.infrastructure.SystemClock\n" +
                        "val debug = BuildConfig.DEBUG\n",
                ),
            ),
        ),
        NearMissCase(
            "MainActivity is the one exported component",
            listOf(
                file(
                    "app/src/main/AndroidManifest.xml",
                    "<manifest $MANIFEST_NS>\n  <application android:allowBackup=\"false\">\n" +
                        "    <activity android:name=\".MainActivity\" android:exported=\"true\" />\n" +
                        "  </application>\n</manifest>\n",
                ),
            ),
        ),
        NearMissCase(
            "features may depend on core",
            listOf(
                file(
                    "features/build.gradle.kts",
                    "dependencies {\n    implementation(project(\":core\"))\n}\n",
                ),
            ),
        ),
        NearMissCase(
            "a justified unchecked cast",
            listOf(
                file(
                    "$INFRA_MAIN/Cast.kt",
                    PACKAGE_INFRA + "// justified: the caller stores only List<String>\n" +
                        "@Suppress(\"UNCHECKED_CAST\")\nfun list(value: Any) = value as List<String>\n",
                ),
            ),
        ),
    )

class ArchitectureGateTest {
    @ParameterizedTest
    @MethodSource("plantedCases")
    fun aPlantedViolationFiresItsRuleAndNoOther(case: PlantedCase) {
        val fired = ArchitectureRules.scan(case.files).map { it.rule }.toSet()
        assertEquals(setOf(case.rule), fired)
    }

    @ParameterizedTest
    @MethodSource("nearMisses")
    fun aNearMissIsNotAViolation(case: NearMissCase) {
        assertEquals(emptyList(), ArchitectureRules.scan(case.files))
    }

    @Test
    fun everyRuleHasAPlantedCase() {
        assertEquals(ArchitectureRules.all.map { it.id }.toSet(), plantedCases.map { it.rule }.toSet())
    }

    @Test
    fun ruleIdsAreUnique() {
        val ids = ArchitectureRules.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size)
    }

    @Test
    fun aViolationReportsTheExactLineAfterMultiLineComments() {
        val text =
            PACKAGE_CORE +
                "/* first\n   second */\n// Instant.now() in a comment\nval now = Instant.now()\n"
        val found = ArchitectureRules.scan(listOf(file("$CORE_MAIN/Lines.kt", text)))
        assertEquals(listOf(6), found.map { it.line })
    }

    @Test
    fun theRealTreeIsClean() {
        val files = SourceTree.load(repositoryRoot())
        assertTrue(
            files.any { it.path == "core/build.gradle.kts" },
            "the gate must read the real core build file",
        )
        assertEquals(emptyList(), ArchitectureRules.scan(files))
    }

    private fun repositoryRoot(): File {
        var directory: File? = File("").absoluteFile
        while (directory != null && !File(directory, "settings.gradle.kts").isFile) {
            directory = directory.parentFile
        }
        return checkNotNull(directory) { "settings.gradle.kts not found above the test working directory" }
    }

    companion object {
        @JvmStatic
        fun plantedCases(): List<PlantedCase> = plantedCases

        @JvmStatic
        fun nearMisses(): List<NearMissCase> = nearMisses
    }
}
