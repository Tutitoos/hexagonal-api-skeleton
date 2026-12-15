# frontend/ts: feature-first frontend skeleton (React Router framework mode · Vite · TypeScript · Tailwind)

Reference implementation of the `ts-frontend` skill. A public site and an authenticated app panel with one feature (`courses`) and one cross-cutting feature (`auth`), verified end to end: `pnpm verify` is green, 16 Playwright specs pass against the production build, and the Docker image builds.

## Pattern → file

| Pattern | Where |
|---|---|
| Thin routes: params, guard, delegate to the feature, render its page | `app/routes/*.tsx`, table in `app/routes.ts` |
| Feature with a fixed folder set and a public API | `app/features/courses/` (`index.ts` browser-safe, `server/index.server.ts` server) |
| Policy in one place, decided on the server | `features/courses/domain/course-policy.ts`, enforced in `server/courses.server.ts` |
| Allowlist validation, only `parsed.data` reaches the store | `features/courses/schemas/course-schema.ts` |
| Server-authoritative identity (only the user id is in the cookie) | `features/auth/server/` |
| Adapters chosen in one file; provisional adapters fail closed | `app/lib/services/services.server.ts` |
| Environment that refuses to run misconfigured | `app/lib/env.server.ts` |
| Two surfaces that share no UI | `app/site/` (public) vs `app/features`, `app/components` (panel) |
| UI layers: `components/ui` primitives, `components/patterns` shared blocks, then features | `app/components/` |
| Typed messages; a missing key in a locale does not compile | `app/i18n/messages.ts` |
| Architecture gate with fix-it messages and a `--since` ratchet | `scripts/gates/check-architecture.ts` (+ tests with planted violations) |
| Smoke over every route, raw i18n keys and console errors fail it | `e2e/smoke/routes.spec.ts` |

## Commands

```sh
pnpm install
pnpm dev                 # http://localhost:3007 (needs APP_TEST_MODE=1 until a real adapter exists)
pnpm verify              # typecheck, lint, format, arch gate, unit tests, build
pnpm exec playwright install chromium && pnpm test:e2e
```

Local demo: `APP_TEST_MODE=1 pnpm dev`, then sign in as `author@example.com` / `author-pass`.

## The gate

`pnpm arch:check` enforces what a linter cannot: the feature tree (only `clients components domain hooks pages preview schemas server store types`, plus `tests/`, no empty folders), imports of other features only through `@/features/<f>` or `@/features/<f>/server/index.server`, no feature imports from routes, no browser code importing server code, and the public site isolated from the panel. Each message says how to fix it. `pnpm arch:check --since <rev>` reports only files changed since `<rev>`: use it as a ratchet when reworking a legacy app.

## Use as a starting point

Copy only this folder; the rest of the repository is other stacks:

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel
cp -R /tmp/open-lintel/frontend/ts <name> && cd <name> && rm -rf skills testdata && git init
pnpm install && pnpm verify
```

Then replace `courses` with your domain and implement the adapters in `app/lib/services/`. Until you do, the production server exits at boot on purpose.

## The skills

`skills/ts-frontend` (write code in the convention), `skills/ts-frontend-audit` (measure an existing frontend, read-only) and `skills/ts-frontend-rework` (adapt it in small green steps). Install by symlink as described in the repository README.

`testdata/legacy-dashboard/` is a synthetic legacy React SPA with planted violations and `testdata/legacy-dashboard.expected.md` is its answer key. It is a separate package, ignored by this project's typecheck, lint, format, gate and tests. Use it to re-test the audit and rework skills after changing them.

## Gotchas found while building it

- Node 25 is odd-numbered and several current tools (Vitest 5, jsdom 31) refuse it; the versions in `package.json` are the ones verified together. Node 25 also ships an experimental `localStorage` that shadows jsdom's under older Vitest: run those suites with `NODE_OPTIONS=--no-experimental-webstorage`.
- Node 25 images no longer include corepack: the Dockerfile installs pnpm with npm.
- `ubuntu-latest` moved to 26.04 and Playwright 1.55 refuses to install browsers there: the CI job is pinned to `ubuntu-24.04` until Playwright is upgraded.
- `react-router-serve` answers `/health` even when every page would fail. Validate configuration at module load (see the last line of `services.server.ts`) so a misconfigured process exits at boot, and test it by running the built server with the bad configuration.
- A zod issue message is not always your own code (a missing field yields zod's type error): never cast `issues[0].message` to your error union; map the codes you own and default the rest.
- `git diff --name-only` prints paths relative to the repository root and `git ls-files` relative to the working directory; use `--relative` or the `--since` ratchet misses files when the project is not at the repository root. macOS `/var` is a symlink to `/private/var`, which also breaks path arithmetic.
- In Playwright, `click()` returns before a form POST finishes: wait for the resulting URL before navigating, or the navigation cancels the request.
- Browsers log every 4xx/5xx document load as a console error; a fixture that fails tests on console errors must be told which responses are expected.
- A static string lookup is a `Record<string, true>`, not a `Set`; `import.meta.main` needs Node ≥ 24.2.
