# Swift iOS app skeleton

Reference skeleton of an offline-first iOS app in Swift 6 and SwiftUI. Tasks are added, completed and read on the device with no network. Sync exchanges them with a remote HTTPS API using a bearer token kept in the Keychain. The point is the structure: pure domain and use cases in `Core`, adapters in `Infrastructure`, SwiftUI in `Features`, and one composition root in `App`. An architecture gate keeps those rules true as the app grows.

Verified with Xcode 27.2 (Swift 6.4.2). The package declares `swift-tools-version: 6.2`, language mode 6, iOS 18 and macOS 15. It uses no Swift 6.4-only feature.

## Contents

- [Commands](#commands)
- [Layers and dependency rules](#layers-and-dependency-rules)
- [Starting point](#starting-point)
- [Configuration](#configuration)
- [Known limits](#known-limits)
- [Gotchas](#gotchas)

## Commands

Needs macOS, Xcode, and `xcodegen` (`brew install xcodegen`). `make verify` is the full local check.

```sh
make verify   # build, test, gate, app: in that order
make build    # swift build, warnings are errors
make test     # swift test on the macOS host: Core, Infrastructure, Features, gate tests
make gate     # architecture gate: dependency rules and forbidden patterns
make app      # generate Tasks.xcodeproj, then build Debug and Release for the iOS Simulator
make clean    # remove .build, DerivedData and the generated project
```

Package tests need no simulator. What that misses is listed under [Known limits](#known-limits).

## Layers and dependency rules

```
App/                    @main entry point and Composition.swift, the only file that wires adapters
Sources/Core/           domain values, ports, use cases; imports Foundation only
Sources/Infrastructure/ URLSession, Keychain, file store, system clock, logging
Sources/Features/       SwiftUI views, Observation view models, navigation
Tools/ArchitectureGate/ the gate: an executable with no dependencies
Tests/                  TestSupport (fakes) and the four test targets
Config/                 xcconfig build settings
openspec/               behaviour contract: specs/todos, sync, configuration, deep-links
testdata/               a deliberately bad legacy app and its answer key, for audit skills
skills/                 agent skills for this skeleton
```

- `Core` imports only Foundation. It reads no clock and no random source; callers pass time and identifiers through the `Clock` and `IDGenerator` ports.
- `Infrastructure` depends on `Core` and implements its ports. It never imports `Features`.
- `Features` depends on `Core` only. It never imports `Infrastructure`.
- Only `App/Composition.swift` imports `Infrastructure` or reads `Bundle.main`.
- `UIKit` is not imported in `Sources/`; features use SwiftUI.

The gate reads Swift under `Sources/` and `App/`, plus configuration files (`plist`, `yml`, `yaml`, `xcconfig`, `json`, `entitlements`) anywhere in the tree, skipping build folders and `testdata/`. It does not scan `Tests/` or `Tools/`. It enforces 19 rules:

| Rule | Forbids |
| --- | --- |
| `core-imports` | any import in Core except Foundation |
| `features-no-infrastructure` | Features importing Infrastructure |
| `infrastructure-no-features` | Infrastructure importing Features |
| `uikit-confined` | UIKit in `Sources/` |
| `core-no-clock` | `Date()` and `Date.now` in Core |
| `core-no-random` | `UUID()`, `.random`, `.randomElement()` and `SystemRandomNumberGenerator` in Core |
| `no-dispatch-queue` | `DispatchQueue`, `DispatchSemaphore`, `DispatchGroup` |
| `no-print` | `print`, `debugPrint`, `NSLog` |
| `no-try-bang` | `try!` |
| `no-as-bang` | `as!` |
| `no-arbitrary-loads` | `NSAllowsArbitraryLoads` in any configuration file |
| `no-userdefaults` | `UserDefaults` |
| `unchecked-needs-justification` | `@unchecked Sendable` and `nonisolated(unsafe)` without a `// justified:` comment |
| `no-task-detached` | `Task.detached` |
| `no-http-literal` | `http://` in `Sources/` code or strings |
| `no-junk-file-names` | files named `utils`, `helpers`, `common`, `manager(s)` or `misc` |
| `composition-root-only` | App files other than `Composition.swift` importing Infrastructure |
| `config-in-composition-root` | `Bundle.main` outside `Composition.swift` |
| `layout` | any module under `Sources/` other than Core, Infrastructure and Features |

## Starting point

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel.git
cp -R open-lintel/mobile/swift my-app
rm -rf my-app/skills my-app/testdata
cd my-app && git init
```

Then rename the app consistently:

1. `Config/Base.xcconfig`: `PRODUCT_NAME`, `PRODUCT_BUNDLE_IDENTIFIER`, `API_BASE_URL`.
2. `Config/Release.xcconfig`: the production host (see [Known limits](#known-limits)).
3. `project.yml`: `name`, `bundleIdPrefix`, and the `Tasks` target and scheme.
4. `Package.swift`: `name` (`TasksKit`).
5. `App/Info.plist`: `CFBundleDisplayName` and the `todos` URL scheme.

Then run `make verify`.

## Configuration

`Config/Base.xcconfig` holds the shared settings. `Debug.xcconfig` and `Release.xcconfig` include it.

| Key | Meaning |
| --- | --- |
| `API_BASE_URL` | Server address. Release must be `https`. Debug may use `http` to a loopback host. Write it as `https:/$()/host`. |
| `PRODUCT_NAME`, `PRODUCT_BUNDLE_IDENTIFIER` | App name and bundle identifier. |
| `MARKETING_VERSION`, `CURRENT_PROJECT_VERSION` | Version string and build number. |
| `IPHONEOS_DEPLOYMENT_TARGET` | Minimum iOS version, 18.0. |
| `SWIFT_STRICT_CONCURRENCY`, `SWIFT_DEFAULT_ACTOR_ISOLATION` | Complete Swift 6 concurrency checking, with MainActor as the default isolation. |
| `SWIFT_TREAT_WARNINGS_AS_ERRORS` | Warnings fail the app build. |

The address reaches the app through the `ApiBaseURL` key in `App/Info.plist`. If it is missing or insecure, the app shows a configuration error screen instead of running.

Per-developer overrides go in `Config/Local.xcconfig`, which is gitignored. Copy `Config/Local.xcconfig.example` to start. `Debug.xcconfig` includes it with `#include?`, so the file is optional.

## Known limits

Each limit below has a `shortcut:` comment at the code it describes.

- No certificate pinning: the system trust store decides which HTTPS servers are trusted (`shortcut:` in `Sources/Infrastructure/Remote/URLSessionRemoteTodos.swift`).
- Every sync sends and receives the whole list, bounded by 5,000 todos and a 4 MiB response (`shortcut:` in `URLSessionRemoteTodos.swift`).
- One long-lived token with no refresh; a 401 asks the user to sign in again (`shortcut:` in `URLSessionRemoteTodos.swift`).
- No todo can be deleted, so a plain union is safe; tombstones are needed before a delete ships (`shortcut:` in `Sources/Core/Domain/TodoMerge.swift`).
- Titles never change after creation, so the local-wins rule never chooses between two edits (`shortcut:` in `TodoMerge.swift`).
- The device clock stamps creation and completion with no skew correction (`shortcut:` in `Sources/Infrastructure/Platform/SystemPorts.swift`).
- The whole list lives in one JSON file rewritten on every change, bounded at 8 MiB (`shortcut:` in `Sources/Infrastructure/Storage/FileTodoStore.swift`).
- Sync runs only when the user asks: no background sync and no retry (`shortcut:` in `Sources/Features/Todos/TodoListViewModel.swift`).
- Sign-in takes a pasted bearer token, not an OAuth or OIDC flow (`shortcut:` in `Sources/Features/Login/LoginViewModel.swift`).
- Deep links use a custom scheme with two routes and no universal links (`shortcut:` in `Sources/Core/Domain/DeepLink.swift`).
- The Release host is a placeholder (`shortcut:` in `Config/Release.xcconfig`).
- The package has no simulator test run. `make verify` runs the package tests on the macOS host, and the iOS-only file-protection assertion never runs. The generated schemes have no test action, so `xcodebuild test -scheme Features` fails with "not currently configured for the test action" (`shortcut:` in `Tests/InfrastructureTests/FileTodoStoreTests.swift`).
- The real Keychain round trip is skipped on unsigned hosts, so `make verify` never proves the entitlement (`shortcut:` in `Tests/InfrastructureTests/KeychainCredentialStoreTests.swift`).
- The gate reads source text with a hand-written lexer, not a Swift parser, and cannot see code produced by macros or build plugins (`shortcut:` in `Tools/ArchitectureGate/SourceLexer.swift`).

## Gotchas

Each item below was observed while building this skeleton.

- xcodegen's `info: path:` block regenerates the file it points at. It overwrote the hand-written `App/Info.plist`, and the built app lost `ApiBaseURL` and the URL scheme. The project now points at the plist through `INFOPLIST_FILE` only.
- A bare `//` starts an xcconfig comment. `https:/$()/api.example.com` expands to `https://api.example.com`, which the built Release `Info.plist` confirmed.
- `#include?` skips a missing file silently, which is why `Local.xcconfig` is optional.
- `appintentsmetadataprocessor` prints `warning: Metadata extraction skipped` even though the app has no App Intents. It is a tool message, not a compiler warning, and `SWIFT_TREAT_WARNINGS_AS_ERRORS` does not turn it into a failure.
- `swift test` prints `Executed 0 tests` lines from XCTest's runner. The Swift Testing lines are the real results.
- `testdata/` holds a deliberately bad app with planted `NSAllowsArbitraryLoads`. The gate skips it, or the real-tree test fails on that fixture.
- Swift's runtime `Regex` rejects lookbehind, and `\b` follows Unicode word rules. The gate writes its boundaries as explicit character classes.
- macOS `/tmp` is a symlink to `/private/tmp`. The gate walks with relative paths, so a symlinked root cannot skew the result.
- `Clock` as a protocol name does not clash with `Swift.Clock` in modules that import Foundation.
- A closure passed where `throws(DomainError)` is expected needs the explicit typed signature. Without it, the thrown type widens to `any Error`.
- A Keychain write from an unsigned test host fails, which is why the real round-trip test skips there.
