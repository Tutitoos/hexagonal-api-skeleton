// AGP 9.0-9.5 ships built-in Kotlin on KGP 2.2.10. This raises the KGP it uses to the catalog version.
// Keep the version here equal to `kotlin` in gradle/libs.versions.toml.
buildscript {
    dependencies {
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.21")
    }
}

plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.jvm) apply false
    alias(libs.plugins.kotlin.compose) apply false
    alias(libs.plugins.kotlin.serialization) apply false
    alias(libs.plugins.spotless)
}

spotless {
    val ktlint = libs.versions.ktlint.get()
    kotlin {
        target(
            "core/src/**/*.kt",
            "infrastructure/src/**/*.kt",
            "features/src/**/*.kt",
            "app/src/**/*.kt",
            "tools/architecture-gate/src/**/*.kt",
        )
        ktlint(ktlint)
    }
    kotlinGradle {
        target("*.gradle.kts", "*/build.gradle.kts", "tools/*/build.gradle.kts")
        ktlint(ktlint)
    }
}

// The one command CI-equivalent verification runs: `./gradlew verify`.
tasks.register("verify") {
    group = "verification"
    description =
        "Format check, every module's tests, lint, both app builds, instrumented test compilation, and the architecture gate."
    dependsOn(
        "spotlessCheck",
        ":core:check",
        ":infrastructure:check",
        ":features:check",
        ":app:check",
        ":tools:architecture-gate:check",
        ":infrastructure:lintDebug",
        ":features:lintDebug",
        ":app:lintDebug",
        ":app:assembleDebug",
        ":app:assembleRelease",
        ":infrastructure:assembleDebugAndroidTest",
        ":tools:architecture-gate:architectureGate",
    )
}
