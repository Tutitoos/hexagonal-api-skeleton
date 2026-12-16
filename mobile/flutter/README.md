# Flutter app skeleton

Reference skeleton of an offline-first mobile app in Flutter and Dart, for Android and iOS. Tasks are added, completed and read on the device with no network. Sync exchanges them with a remote HTTPS API using a bearer token kept in the platform keystore. The point is the structure: a pure Dart `core` with the domain, ports and use cases; adapters in `infrastructure`; Flutter screens in `features`; and one composition root in `app`. An architecture gate keeps those rules true as the app grows.

It mirrors `mobile/swift` and `mobile/kotlin` with the same four specs (todos, sync, configuration, deep-links), so the three skeletons can be compared side by side. Its ports are abstract interface classes owned by `core`.

Verified on macOS arm64 with Flutter 3.44.8 and Dart 3.12.2: Android with the Gradle 9.1.0 wrapper on JDK 21, and the iOS simulator with Xcode 27.2 and CocoaPods 1.17.0.

## Contents

- [Commands](#commands)
- [Layers and dependency rules](#layers-and-dependency-rules)
- [Starting point](#starting-point)
- [Configuration](#configuration)
- [Known limits](#known-limits)
- [Gotchas](#gotchas)

## Commands

Run everything from this folder. You need the Flutter SDK; JDK 21 for Android builds; Xcode and CocoaPods for iOS builds.

```sh
make verify     # get, format check, analyze, every package's tests, the gate, debug apk, openspec validation
make get        # resolve the whole workspace into the single root pubspec.lock
make format     # dart format --set-exit-if-changed over app, packages and tool
make analyze    # flutter analyze --fatal-infos
make test       # core (dart test), infrastructure, features, app (flutter test), gate (dart test)
make gate       # architecture gate: dependency rules and forbidden patterns
make apk        # debug Android build
make build-ios  # debug iOS simulator build, no code signing (macOS only)
make openspec   # validate every spec under openspec/ (runs npx, so it needs network access)
make clean      # remove build products
```

`make verify` does not build iOS; run `make build-ios` on a Mac. Unit tests need no device or simulator, because the platform keystore sits behind a seam and the tests never reach a real Keychain or Keystore.

Android builds need JDK 21 in `JAVA_HOME`; see [Gotchas](#gotchas).

## Layers and dependency rules

```
packages/core/            pure Dart: domain values, ports, use cases
packages/infrastructure/  HTTPS sync, platform keystore, atomic file store, clock, ids, logging
packages/features/        screens, ChangeNotifier state holders, navigation; depends on core only
app/                      the Flutter app: main, composition root, fail-closed configuration, platform manifests
tool/architecture_gate/   the gate: a pure Dart program with no dependencies
openspec/                 behaviour contract: specs/todos, sync, configuration, deep-links
```

- `core` imports only `dart:async`, `dart:convert`, `dart:core`, `dart:math`, `package:meta` and its own files. It has no Flutter, no `dart:io` and no ambient clock or random source: callers pass time through the `Clock` port and identifiers through `IdGenerator`.
- `infrastructure` depends on `core` and implements its ports. It never depends on `features`.
- `features` depends on `core` only. It never depends on `infrastructure` and does no I/O itself.
- Only `app/lib/composition.dart` imports `infrastructure`, which the gate enforces. It is also the only file that reads `--dart-define` values, by convention. Dependency injection is manual.
- The workspace resolves every member from the single root `pubspec.lock`.

The gate reads the root pubspec, each package and the app, and skips build output and generated folders. It enforces 20 rules. Each rule has a planted violation in `tool/architecture_gate/test` that must fire that rule and no other. A meta-test fails when a rule has no planted case, and a test runs the gate over this real tree and expects no violations.

The repository also holds `testdata/` (a deliberately bad legacy app with its answer key) and `skills/`. Neither is part of the skeleton, and the starting point below removes them.

## Starting point

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel.git
cp -R open-lintel/mobile/flutter my-app
rm -rf my-app/skills my-app/testdata
cd my-app && git init
```

Then rename the app consistently:

1. Package names: `name:` in the root `pubspec.yaml` (`todos_workspace`), in `packages/*/pubspec.yaml`, in `app/pubspec.yaml` (`todos_app`) and in `tool/architecture_gate/pubspec.yaml`; then every `package:todos_*` import.
2. Android: `namespace` and `applicationId` in `app/android/app/build.gradle.kts`; the `package` line of `app/android/app/src/main/kotlin/dev/openlintel/todos/MainActivity.kt`, with the file moved to the matching folder.
3. iOS: `PRODUCT_BUNDLE_IDENTIFIER` in `app/ios/Runner.xcodeproj/project.pbxproj`, and `CFBundleURLName` in `app/ios/Runner/Info.plist`.
4. The `todos` URL scheme: `_prefix` in `packages/core/lib/src/domain/deep_link.dart`, the literal in `app/lib/initial_link.dart`, the `<data>` element in `app/android/app/src/main/AndroidManifest.xml`, and `CFBundleURLSchemes` in `app/ios/Runner/Info.plist`.
5. The rules in `tool/architecture_gate/lib/src/rules.dart` and `source_tree.dart` refer to these folders and package names; update them with the rename, then run `make gate`.

Then run `make verify`.

## Configuration

The server address is a build-time value:

```sh
flutter run --dart-define=API_BASE_URL=http://10.0.2.2:8080                     # debug, Android emulator
flutter build apk --release --dart-define=API_BASE_URL=https://api.example.com  # release
```

| Build mode | Accepted `API_BASE_URL` |
| --- | --- |
| release, profile | `https://...` only |
| debug | `https://...`, or `http://` to `localhost`, `127.0.0.1` or `10.0.2.2` |

A missing, malformed or insecure address shows `ConfigurationErrorScreen` and no list. The check lives in `app/lib/app_config.dart` and in `ServerEndpoint` in `core`. `HttpRemoteTodos` refuses plain HTTP unless its build opted in, so the release rule does not depend on the manifests. The manifests are a second layer: the main Android manifest keeps `usesCleartextTraffic` off, only the debug network security configuration names the development hosts, and the iOS `Info.plist` declares no App Transport Security exception.

## Known limits

Each limit below has a `shortcut:` comment at the code it describes.

- No certificate pinning: the platform trust store decides which HTTPS servers are trusted (`packages/infrastructure/lib/src/remote/http_remote_todos.dart`).
- Every sync sends and receives the whole list, bounded by 5,000 todos and a 4 MiB response (`http_remote_todos.dart`).
- One long-lived token with no refresh; a 401 asks the user to sign in again (`http_remote_todos.dart`).
- No todo can be deleted, so a plain union is safe; tombstones are needed before a delete ships (`packages/core/lib/src/domain/todo_merge.dart`).
- Titles never change after creation, so the local-wins rule never chooses between two edits (`todo_merge.dart`).
- The device clock stamps creation and completion with no skew correction (`packages/infrastructure/lib/src/platform/system_ports.dart`).
- The whole list lives in one JSON file rewritten on every change, read under an 8 MiB bound (`packages/infrastructure/lib/src/storage/file_todo_store.dart`).
- On iOS the list sits in Application Support, which iCloud backs up; excluding it needs a plugin (`file_todo_store.dart`).
- A wiped or invalidated keystore entry makes the stored token unreadable, so the user signs in again (`packages/infrastructure/lib/src/credentials/secure_credential_store.dart`).
- Sync runs only when the user asks: no background sync and no retry (`packages/features/lib/src/todos/todo_list_controller.dart`).
- Sign-in takes a pasted bearer token, not an OAuth or OIDC flow (`packages/features/lib/src/login/login_controller.dart`).
- Deep links use a custom scheme with two routes and no app links (`packages/core/lib/src/domain/deep_link.dart`).
- Only the link that launches the app is read; links opened while it runs are ignored (`app/lib/composition.dart`).
- The release build is signed with the debug key (`app/android/app/build.gradle.kts`).
- The gate's rules are regular expressions over lines, so they catch the spellings in this repository and not every equivalent construct (`tool/architecture_gate/lib/src/rules.dart`).
- The gate scans a fixed list of roots, so a new top-level folder of Dart code is unchecked until it is added (`tool/architecture_gate/lib/src/source_tree.dart`).

## Gotchas

- Flutter is pinned to 3.44.8 (CI and local). A newer stable deprecates `package:flutter/material.dart` in favour of `package:material_ui`, and `flutter analyze --fatal-infos` fails on it. Upgrading Flutter means migrating that import in `packages/features` and `app` in the same change, then bumping the pin in `.github/workflows/ci.yaml`.
- Android builds need JDK 21. This machine's default JDK is 27, which did not build the app. Install `openjdk@21` and set `JAVA_HOME` for every Android build, including CI. The Gradle wrapper is 9.1.0.
- `make get` resolves the whole workspace. A pub workspace keeps one root `pubspec.lock`, and each member sets `resolution: workspace`.
- A YAML `description:` containing a colon does not parse; quote it.
- `curly_braces_in_flow_control_structures` fails `flutter analyze --fatal-infos` on an `if` whose body sits on the next line without braces. Use braces for every multi-line `if`.
- Dart's Unicode property classes in a `RegExp` (`\p{Cc}`) need `unicode: true`. `TodoTitle` sets it.
- `http` 1.7 cancels a request through `AbortableRequest(abortTrigger:)`, not an `abort()` method. The IO client is `package:http/io_client.dart`.
- The socket tests in `packages/infrastructure/test/remote` bind a real `HttpServer` on `127.0.0.1` and run under plain `flutter test`.
- `flutter create --platforms=android,ios --empty app` writes `test/`, `README.md`, `analysis_options.yaml`, `.idea/`, `*.iml`, `android/local.properties` and a `pubspec.lock`. This skeleton removes or replaces them.
- The `app/android/.gitignore` that `flutter create` writes ignores `gradlew`, `gradlew.bat` and `gradle-wrapper.jar`. This skeleton removes those lines, so a clean clone keeps the wrapper that the Android build runs.
- The Xcode 27 SDK rejects iOS deployment targets below 15.0. The Flutter template sets 13.0 in `Runner.xcodeproj` and in the Podfile, and the generated `Flutter.podspec` declares 13.0 for the engine pod. This skeleton sets 15.0 in the project and the Podfile, and its `post_install` sets 15.0 on every pod target. `Flutter.podspec` is regenerated by the Flutter tool, so do not edit it.
- `flutter build ios` runs `pod install`, so CocoaPods must be on `PATH`.
- `make openspec` runs `npx -y @fission-ai/openspec@latest`, so it needs network access and always uses the latest CLI.

The skeleton is built and unit-tested, not run. No device or simulator has launched the app, so the Keychain and Keystore paths, the cold-start deep link, and the Android debug network configuration are unverified on a device. The cold-start link handling in `app/lib/initial_link.dart` assumes that the platform hands over a path route such as `/todo/<uuid>`; that comes from reading the code, not from a device run.
