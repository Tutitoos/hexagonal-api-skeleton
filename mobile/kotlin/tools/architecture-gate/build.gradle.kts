// The architecture gate: a plain JVM program that reads the module sources and fails on forbidden structure.
plugins {
    alias(libs.plugins.kotlin.jvm)
}

kotlin {
    jvmToolchain(21)
}

dependencies {
    testImplementation(libs.kotlin.test.junit5)
    testImplementation(libs.junit.jupiter)
    testRuntimeOnly(libs.junit.platform.launcher)
}

tasks.test {
    useJUnitPlatform()
}

// Runs the gate over the whole repository. Any violation fails the build; `check` depends on this task.
val architectureGate =
    tasks.register<JavaExec>("architectureGate") {
        group = "verification"
        description = "Fails when a module dependency or a forbidden pattern breaks the architecture rules."
        classpath = sourceSets.main.get().runtimeClasspath
        mainClass.set("dev.openlintel.gate.MainKt")
        args(rootProject.projectDir.absolutePath)
        outputs.upToDateWhen { false }
    }

tasks.named("check") {
    dependsOn(architectureGate)
}
