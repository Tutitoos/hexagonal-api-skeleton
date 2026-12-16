# open-lintel

Verified reference skeletons for common kinds of projects, each with the agent skills that build, audit and rework projects of that kind. A skeleton is real code that compiles, lints and passes its tests; a skill is the convention written down so a coding agent follows it.

| Path | What | Status |
|---|---|---|
| [`api/go`](api/go) | Hexagonal API: Go, Gin, GraphQL, PostgreSQL, CQRS, JWT, OpenTelemetry, optional MCP | done, CI green |
| [`api/ts`](api/ts) | The same API conventions in TypeScript: Hono, graphql-yoga, pg, jose, OpenTelemetry, MCP | done, CI green |
| [`api/rust`](api/rust) | The same API conventions in Rust: Axum, async-graphql, sqlx, tracing/OpenTelemetry, rmcp; the architecture is the Cargo workspace | done, CI green |
| [`worker/go`](worker/go) | Durable job worker: leases, bounded pool, retries, quota, cancellation, swappable sources, fail-closed config | done, CI green |
| [`frontend/ts`](frontend/ts) | Feature-first frontend: React Router framework mode, Vite, zod, Tailwind, server-authoritative auth, architecture gate | done, CI green |
| [`mobile/swift`](mobile/swift) | iOS app: SwiftUI, Swift 6, pure `Core` + `Infrastructure` + `Features` modules, Keychain, fail-closed config, architecture gate | done, CI green |
| [`mobile/kotlin`](mobile/kotlin) | Android app: Jetpack Compose, coroutines, pure `:core` JVM module + `:infrastructure` + `:features`, Keystore, fail-closed config, architecture gate | done, CI green |
| [`mobile/flutter`](mobile/flutter) | Flutter app: pub workspace with a pure-Dart `core` + `infrastructure` + `features`, secure storage, fail-closed `--dart-define` config, architecture gate | done, CI green |
| [`scripts/python`](scripts/python) | Scripts and small services: pure core + ports + adapters, idempotent runs, fail-closed config, uv, ruff, mypy --strict, optional FastAPI service | done, CI green |

Each folder is self-contained: copy only the one you need. See its own `README.md`.

## Skills

Every stack ships three skills under `<kind>/<lang>/skills/`: one to write code in the convention, one to **audit** an existing project against it (read-only), one to **rework** it in small green steps. Install them by symlink, not copy, so `git pull` updates them everywhere:

```sh
git clone https://github.com/Tutitoos/open-lintel ~/src/open-lintel
for s in go-hexagonal-api go-hexagonal-audit go-hexagonal-rework; do
  ln -s ~/src/open-lintel/api/go/skills/$s ~/.omp/agent/skills/$s
done
for s in ts-hexagonal-api ts-hexagonal-audit ts-hexagonal-rework; do
  ln -s ~/src/open-lintel/api/ts/skills/$s ~/.omp/agent/skills/$s
done
for s in rust-hexagonal-api rust-hexagonal-audit rust-hexagonal-rework; do
  ln -s ~/src/open-lintel/api/rust/skills/$s ~/.omp/agent/skills/$s
done
for s in flutter-app flutter-app-audit flutter-app-rework; do
  ln -s ~/src/open-lintel/mobile/flutter/skills/$s ~/.omp/agent/skills/$s
done
for s in kotlin-android kotlin-android-audit kotlin-android-rework; do
  ln -s ~/src/open-lintel/mobile/kotlin/skills/$s ~/.omp/agent/skills/$s
done
for s in swift-ios swift-ios-audit swift-ios-rework; do
  ln -s ~/src/open-lintel/mobile/swift/skills/$s ~/.omp/agent/skills/$s
done
for s in py-scripts py-scripts-audit py-scripts-rework; do
  ln -s ~/src/open-lintel/scripts/python/skills/$s ~/.omp/agent/skills/$s
done
for s in ts-frontend ts-frontend-audit ts-frontend-rework; do
  ln -s ~/src/open-lintel/frontend/ts/skills/$s ~/.omp/agent/skills/$s
done
for s in go-worker go-worker-audit go-worker-rework; do
  ln -s ~/src/open-lintel/worker/go/skills/$s ~/.omp/agent/skills/$s
done
```

## Adding a stack

A stack is done when its skeleton passes its own lint and tests in CI, its three skills have been run by an agent against a fixture with a known answer key, and the skills' misses have been fixed. `api/go/testdata/`, `api/ts/testdata/`, `api/rust/testdata/`, `scripts/python/testdata/`, `mobile/swift/testdata/`, `mobile/kotlin/testdata/`, `mobile/flutter/testdata/`, `frontend/ts/testdata/` and `worker/go/testdata/` show the fixture and answer key.

The skeletons are derived from patterns, not copied from any product: no code, guides or names of private projects are included.

### How the skills were tested

Each audit and rework skill was run by fresh agents against its fixture, and the results were scored against the answer key. Audits were stable on a small model. A full rework (security fixes, scaffolding, slices, final audit) is long: small-model agents (Haiku-class) usually ran out of budget or stopped to ask before the final audit. Use a Sonnet-class model or better for `*-rework`.

Rework results with Sonnet-class agents, after the skills were corrected from the Haiku runs:

| Stack | Commits | Every commit green (checked in a clean export of each commit) | Findings, before → after |
|---|---|---|---|
| Go | 20 | yes (agent's own per-commit check) | final audit run; one product decision open |
| Rust | 30 | yes, 30 of 30 | final audit run by the agent |
| Python | 28 | yes (agent's own check in a clean clone) | 1 open: secret rotation |
| Swift | 25 | yes, 25 of 25 | 26 → 0 open in code; 2 unverified (secret rotation, data protection class) |
| Kotlin | 26 | agent's check; one red commit rebuilt | 27 → 1 open (optional X1) |
| Flutter | 26 | agent's check; 24 of 26 walked | 25 → 1 open (no pagination) |

The mobile rework skills require slicing one screen per commit: shared adapters first, legacy singletons turned into thin facades, then one screen per commit. Swift, Kotlin and Flutter followed it in their last runs, apart from one grouped Notes commit in Swift. Two bugs in the retest harness (shared build cache, wrong scheme) first looked like red commits and were fixed before counting.

Not verified: every stack was run once, on one fixture, so this is not a benchmark; no run was exercised on a device, emulator or real backend; GitHub CI was not run on any rework branch; OpenSpec validation of reworked projects was skipped where it needed network access; leaked secrets stay in git history until the owner rotates them.

## License

[MIT](LICENSE). The skeletons, skills and fixtures are free to copy and adapt.
