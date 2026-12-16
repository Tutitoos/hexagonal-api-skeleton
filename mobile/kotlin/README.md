# Android app skeleton (Kotlin)

Reference skeleton of an offline-first Android app in Kotlin and Jetpack Compose. Tasks are added, completed and read on the device with no network. Sync exchanges them with a remote HTTPS API using a bearer token kept in the Android Keystore. The point is the structure: pure domain and use cases in `core`, adapters in `infrastructure`, Compose screens in `features`, and one composition root in `app`. An architecture gate keeps those rules true as the app grows.

It implements the same app as `mobile/swift`, with the same domain names, use cases, ports and specs, so the two skeletons can be compared side by side.

Verified on macOS arm64 with JDK 21, Android Gradle Plugin 9.5.3, Kotlin 2.4.21, Gradle 9.9.3, `compileSdk` 37.1, `targetSdk` 37 and `minSdk` 26.

## Contents

- [Commands](#commands)
- [Layers and dependency rules](#layers-and-dependency-rules)
- [Starting point](#starting-point)
- [Configuration](#configuration)
- [Known limits](#known-limits)
- [Gotchas](#gotchas)

## Commands

Needs JDK 21 and the Android SDK. Run everything from this folder; `./gradlew` is the only entry point.

```sh
./gradlew verify                  # the full local check: everything listed below
./gradlew check                   # each module's check task, which includes the architecture gate
./gradlew spotlessCheck           # ktlint over Kotlin and Gradle sources
./gradlew spotlessApply           # apply ktlint formatting
./gradlew lintDebug               # Android Lint, warnings are errors, no baseline
./gradlew assembleDebug assembleRelease
./gradlew architectureGate        # dependency rules and forbidden patterns
./gradlew :infrastructure:assembleDebugAndroidTest   # compiles the instrumented tests
./gradlew clean
npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive
```

Unit tests run on the JVM and need no device. The instrumented test in `infrastructure` needs a device or emulator and is not part of `verify`; see [Known limits](#known-limits).

## Layers and dependency rules

```
core/                   pure JVM: domain values, ports, use cases; kotlin, coroutines and java.time only
infrastructure/         Android library: OkHttp remote, file store, Keystore, Logger, system adapters
features/               Android library: Compose screens, ViewModels, navigation, strings
app/                    application: manifest, network security config, Composition.kt, MainActivity
tools/architecture-gate/ the gate: a JVM program with no project dependencies
testdata/               a deliberately bad legacy app and its answer key, for audit skills
skills/                 agent skills for this skeleton
openspec/               behaviour contract: specs/todos, sync, configuration, deep-links
```

- `core` has no Android plugin and no project dependencies. It reads no clock, random source or dispatcher; callers pass time, identifiers and dispatchers through the `Clock`, `IdGenerator` and dispatcher ports.
- `infrastructure` depends on `core` and implements its ports. It never depends on `features`.
- `features` depends on `core` only. It never depends on `infrastructure`, and it reads no configuration.
- Only `app/src/main/kotlin/dev/openlintel/todos/app/Composition.kt` imports `infrastructure` or reads `BuildConfig`. It is the composition root and wires the adapters into the screens.
- `app` is the only module that depends on the others. No other module depends on `:app`.
- Dependency injection is manual, in `Composition.kt`. The skeleton uses no DI framework.

The gate reads the build file and every `.kt` and `.xml` under `src/` of the four app modules. It skips `testdata/`, `skills/` and build output, because those sit outside module source sets. It enforces 23 rules:

| Rule | Forbids |
| --- | --- |
| `core-build-android-free` | the Android plugin or an `android {}` block in `core/build.gradle.kts` |
| `core-build-no-project-deps` | any project dependency from `core` |
| `features-no-infrastructure` | `features` depending on or importing `infrastructure` |
| `infrastructure-no-features` | `infrastructure` depending on or importing `features` |
| `core-no-ambient-inputs` | clocks, random sources and `Dispatchers` in `core` |
| `core-import-allow-list` | imports in `core` outside `kotlin`, `kotlinx.coroutines`, `java.time`, `java.util` and its own package |
| `banned-concurrency` | `GlobalScope`, `AsyncTask` and raw threads |
| `no-run-blocking` | `runBlocking` in main sources |
| `no-double-bang` | `!!` |
| `logging-only-in-logger` | logging outside the `infrastructure` Logger wrapper |
| `shared-preferences-justified` | `SharedPreferences` without a `// justified:` comment |
| `webview-js-justified` | JavaScript bridges or enabled WebView JavaScript without a `// justified:` comment |
| `no-world-accessible-files` | `MODE_WORLD_READABLE` and `MODE_WORLD_WRITEABLE` |
| `no-java-serialization` | `ObjectInputStream` and `ObjectOutputStream` |
| `unchecked-cast-justified` | `@Suppress("UNCHECKED_CAST")` without a `// justified:` comment |
| `no-cleartext-literal` | `http://` literals in main sources |
| `no-trust-all` | trust managers or hostname verifiers that accept everything |
| `no-vague-names` | files or types named `Utils`, `Helper`, `Manager` or `Common` |
| `build-config-only-in-composition` | `BuildConfig` outside `Composition.kt` |
| `composition-root-only` | `infrastructure` imports in `app` outside `Composition.kt` |
| `manifest-hardening` | `allowBackup`, `usesCleartextTraffic` or `cleartextTrafficPermitted` set to true in main manifests and resources |
| `manifest-exported-main-activity-only` | exported components other than `MainActivity` |
| `only-app-depends-on-every-module` | a module other than `app` depending on `:app` |

Each rule has a planted violation in `ArchitectureGateTest`, and a meta-test fails when a rule lacks one. A test also runs the gate over this real tree and expects no violations.

## Starting point

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel.git
cp -R open-lintel/mobile/kotlin my-app
rm -rf my-app/skills my-app/testdata
cd my-app && git init
```

Then rename the app consistently:

1. `settings.gradle.kts`: `rootProject.name`.
2. `app/build.gradle.kts`: `namespace` and `applicationId`, and the `API_BASE_URL` values.
3. The package `dev.openlintel.todos`: rename it under `core`, `infrastructure`, `features` and `app`, and in the gate. The gate names the package in `tools/architecture-gate/src/main/kotlin/dev/openlintel/gate/ArchitectureRules.kt` (`COMPOSITION_ROOT`, `LOGGER`, the `core` import prefixes and the `infrastructure` and `features` import checks) and in `ArchitectureGateTest.kt`. Change those too, or the gate fails on the renamed tree.
4. `app/src/main/res/values/strings.xml`: `app_name`.
5. `app/src/main/AndroidManifest.xml`: keep the `todos` scheme only if you keep the deep-link grammar; `DeepLink` parses that scheme.

Then run `./gradlew verify`.

## Configuration

The server address is the `API_BASE_URL` build field, set per build type in `app/build.gradle.kts`.

| Build type | `API_BASE_URL` | Cleartext |
| --- | --- | --- |
| `debug` | `http://10.0.2.2:8080` (the emulator's alias for the host machine) | allowed only to `10.0.2.2`, `localhost` and `127.0.0.1`, through `app/src/debug/res/xml/network_security_config.xml` |
| `release` | `https://api.example.com` (placeholder) | not allowed anywhere; the main manifest sets `usesCleartextTraffic="false"` |

`AppConfiguration` validates the address once at startup. A release build accepts only `https`. A debug build also accepts `http` to `localhost`, `127.0.0.1` or `10.0.2.2`. Credentials, query strings, fragments, ports outside 1 to 65535 and addresses over 2048 bytes are rejected. A rejected address shows `ConfigurationErrorScreen` and no list.

`minSdk` is 26. Release builds run R8 with `proguard-rules.pro`, which is empty by design. The release build is not signed; see [Known limits](#known-limits).

## Known limits

Each limit below has a `shortcut:` comment at the code it describes.

- The deep-link scheme is custom, with two routes and no app links (`shortcut:` in `core/src/main/kotlin/dev/openlintel/todos/core/domain/DeepLink.kt`).
- No todo can be deleted, so a plain union is safe. Tombstones are needed before the first delete ships (`shortcut:` in `core/.../domain/TodoMerge.kt`).
- Titles never change after creation, so the local-wins rule never chooses between two edits (`shortcut:` in `core/.../domain/TodoMerge.kt`).
- The device clock stamps creation and completion with no skew correction (`shortcut:` in `infrastructure/src/main/kotlin/dev/openlintel/todos/infrastructure/platform/SystemPorts.kt`).
- The whole list lives in one JSON file rewritten on every change, bounded at 8 MiB (`shortcut:` in `infrastructure/.../storage/FileTodoStore.kt`).
- No certificate pinning: the system trust store decides which HTTPS servers are trusted (`shortcut:` in `infrastructure/.../remote/OkHttpRemoteTodos.kt`).
- Every sync sends and receives the whole list, bounded by 5,000 todos and a 4 MiB response (`shortcut:` in `OkHttpRemoteTodos.kt`).
- One long-lived token with no refresh; a 401 asks the user to sign in again (`shortcut:` in `OkHttpRemoteTodos.kt`).
- A wiped or invalidated Keystore key makes the stored token unreadable, so the user signs in again (`shortcut:` in `infrastructure/.../credentials/EncryptedCredentialStore.kt`).
- The Keystore key is checked only by an instrumented test, and that test runs only on a device before a release (`shortcut:` in `infrastructure/src/androidTest/kotlin/dev/openlintel/todos/infrastructure/credentials/AndroidKeystoreKeyTest.kt`).
- Sync runs only when the user asks: no background sync and no retry (`shortcut:` in `features/src/main/kotlin/dev/openlintel/todos/features/todos/TodoListViewModel.kt`).
- Sign-in takes a pasted bearer token, not an OAuth or OIDC flow (`shortcut:` in `features/.../login/LoginViewModel.kt`).
- Detail view models stay in the activity store until it is destroyed, one per todo opened (`shortcut:` in `features/.../navigation/AppRoot.kt`).
- The release host is a placeholder, and the release build is unsigned (`shortcut:` in `app/build.gradle.kts`).
- The gate reads source text with a hand-written scanner, not the Kotlin compiler, and its rules are regular expressions, so it catches the spellings in this repository and not every equivalent construct (`shortcut:` in `tools/architecture-gate/src/main/kotlin/dev/openlintel/gate/SourceLexer.kt` and `ArchitectureRules.kt`).
- The gate checks a fixed list of four modules, so a new module is unchecked until it is added to the list (`shortcut:` in `tools/architecture-gate/src/main/kotlin/dev/openlintel/gate/SourceTree.kt`).

## Gotchas

Each item below was observed while building this skeleton.

- The default JDK on the verifying machine was 27. The build ran with JDK 21 (`brew install openjdk@21`), set through `JAVA_HOME`. Use JDK 21 for every Gradle command.
- The Android Gradle Plugin 9.0 to 9.5 ships built-in Kotlin tied to Kotlin 2.2.10. The root `build.gradle.kts` raises the Kotlin plugin on the build classpath to the version in `gradle/libs.versions.toml`. Keep the two versions equal.
- Compose 1.13 requires API 37.1 at compile time, and `okhttp-android` 5.5.1 requires API 37 or later, so `compileSdk` is 37.1 in every module that compiles Android code.
- An adaptive icon in a qualified folder such as `mipmap-anydpi` is invisible to the manifest's default lookup, so `@mipmap/ic_launcher` fails with "resource not found". The icon sits in an unqualified `mipmap/` folder. Lint reports `mipmap-anydpi-v26` as an obsolete `SDK_INT` folder when `minSdk` is 26.
- Spotless's ktlint enforces a 120-column limit here, and the 140-column setting in `.editorconfig` did not change it. Wrap long code lines.
- The SDK location comes from `local.properties` (`sdk.dir`), which is gitignored, or from `ANDROID_HOME` when the file is absent.
- Android Keystore exists only on a device or emulator. The JVM tests exercise the AES-GCM format with a software key, and `AndroidKeystoreKeyTest` is the only check of the hardware-backed key.
- `testOptions.unitTests.isReturnDefaultValues` is set, so `android.util.Log` calls return defaults in JVM tests instead of throwing.
- `.gradle`, `build/`, `.kotlin`, `local.properties`, `.idea` and APKs are gitignored. `./gradlew clean` removes the build products.
