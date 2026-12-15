# TypeScript hexagonal API skeleton

Reference skeleton of a TypeScript backend: hexagonal architecture, CQRS, GraphQL only, PostgreSQL, a transactional outbox, JWT authentication with authorization in the application handlers, OpenTelemetry, an opt-in MCP server and OpenSpec. It is the TypeScript twin of [`api/go`](../go): same domain (`Course`, `Author`), same observable behaviour (error codes, policies, outbox semantics, telemetry signals).

Node 25 runs the TypeScript directly (type stripping): there is no build step. Only erasable syntax is allowed (no enums, namespaces or constructor parameter properties).

```sh
pnpm install
docker compose up -d postgres
APP_ENV=local APP_DBMIGRATE=true pnpm start     # http://localhost:8080/playground
pnpm token --sub 11111111-1111-4111-8111-111111111111 --roles admin   # dev JWT
pnpm verify                                    # generate, typecheck, lint, format, architecture gate, tests
```

## Layout

```
src/kit/            contracts without logic (Context, Principal, buses, Transactor, Clock)
src/domain/         value objects, aggregates, errors, events, write ports
src/<gerund>/       one use case per folder: creating/ registering/ finding/ increasing/
src/platform/       graphql, server (Hono), mcpserver, auth, storage/postgres, bus, errcode, telemetry
src/bootstrap/      config (zod, APP_*) and the composition root: the only place that builds adapters
scripts/gates/      architecture gate: the dependency rules, enforced (`pnpm arch:check`)
openspec/           behaviour contract (`pnpm specs`)
sql/migrations/     forward/backward SQL migrations
skills/             ts-hexagonal-api, ts-hexagonal-audit, ts-hexagonal-rework
testdata/           a deliberately bad legacy API and the answer key the audit skill is scored against
```

## Rules that matter

- Dependencies point inwards; `pnpm arch:check` fails on a forbidden import (`--since <rev>` only judges changed files, for migrations).
- GraphQL is the only API; REST is just `GET /health`. `/mcp` exists only with `APP_MCPENABLED=true`, behind the same JWT.
- Every handler starts with `requirePrincipal(ctx)` and its policy; a denied caller never reaches a port.
- The default environment is `production`: the dev JWT secret, introspection, the playground and the local database URL need `APP_ENV=local`. `APP_JWTSECRET` (>= 32 bytes) and `APP_DBURL` are mandatory otherwise: the process refuses to start.
- Events are stored in the same transaction as the aggregate (outbox) and relayed at-least-once; subscribers must be idempotent.
- Telemetry is off by default and lives only in `platform/telemetry`: bus decorators, a Hono middleware and a yoga plugin.

## Known limits

- HS256 with one shared secret (`shortcut:` in `platform/auth/jwt.ts`); move to RS256/ES256 + JWKS with an external IdP.
- A poison outbox event blocks the queue behind it (`shortcut:` in the relay).
- GraphQL complexity counts executed fields; it does not multiply by `first`.
- GraphQL parse/validation failures produce no metric.
- Tested only against PostgreSQL 17 in a testcontainer, on Node 25.

## Gotchas

- Dependencies are pinned to releases older than pnpm 12's `minimumReleaseAge` (one day): a frozen install in Docker/CI fails on fresher ones. Bump after they age.
- The OpenTelemetry packages must come from one consistent line (3.x here); mixing 2.x SDKs with API 1.10 gives unmet peers.
- pnpm 12 fails a frozen install on unreviewed dependency build scripts; `pnpm-workspace.yaml` denies the three transitive ones (`allowBuilds`). A new one needs a decision there.
- In Vitest, a bare `graphql` import can resolve to a second copy next to graphql-yoga, which breaks `instanceof`; the GraphQL adapter imports `graphql/index.js` to share the instance.
- The gate only sees static imports; a dynamic `import()` is invisible to it.
- Integration tests need Docker (`DOCKER_HOST=unix://…` for a non-standard socket); `SHORT=1 pnpm test` skips them.
