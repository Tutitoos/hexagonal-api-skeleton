# api/go: hexagonal API skeleton (Go · Gin · GraphQL/gqlgen · PostgreSQL · CQRS)

Reference implementation of the `go-hexagonal-api` skill. One bounded context (`mooc`) with two aggregates
(`Course`, `Author`), verified end to end: `make generate lint test` is green and the running service was
exercised against a real PostgreSQL.

## Pattern → file

| Pattern | Look at |
|---|---|
| Value objects, aggregate, event recording, port | `internal/course.go`, `internal/author.go`, `internal/errors.go`, `internal/events.go` |
| Write use case: service + command + handler, atomic save+event | `internal/creating/`, `internal/registering/` |
| Read use case: query + handler + read model + `Reader` port, keyset pagination | `internal/finding/query.go` |
| Event subscriber (idempotent) | `internal/increasing/counter.go` |
| Buses | `kit/{command,query,event}`, `internal/platform/bus/inmemory/bus.go` |
| Transaction in `ctx` | `kit/transaction`, `internal/platform/storage/postgres/tx.go` |
| Transactional outbox + relay | `internal/platform/storage/postgres/outbox.go`, `sql/migrations/000001_init.up.sql` |
| Repository / Reader with pgx, error translation | `internal/platform/storage/postgres/{repository,reader}.go` |
| GraphQL adapter: schema, resolvers, dataloader, error presenter, limits | `internal/platform/graphql/` |
| Gin transport (`/graphql`, `/health`, local-only playground) | `internal/platform/server/` |
| Authentication: JWT verify (HS256) + Gin middleware that stores the `Principal` in `ctx` | `internal/platform/auth/jwt/`, `internal/platform/server/middleware/authn/`, `kit/auth/` |
| Authorization: a policy at the top of each command/query handler | `internal/creating/command.go` (`authorize`), `internal/registering/author.go`, `internal/finding/query.go` |
| Local token for manual testing | `make token SUB=<uuid> ROLES=admin` (`cmd/devtoken`) |
| Telemetry setup (OTLP or stdout), slog `trace_id`, command/query bus decorators | `internal/platform/telemetry/` |
| Single error → code classification (GraphQL presenter and telemetry share it) | `internal/platform/errcode/` |
| Gin spans (`otelgin`), pgx spans and pool metrics (`otelpgx`), outbox trace link + gauges | `internal/platform/server/server.go`, `internal/platform/storage/postgres/{telemetry,outbox}.go` |
| GraphQL operation span and duration metric | `internal/platform/graphql/telemetry.go` |
| In-memory recorder for telemetry tests | `internal/platform/telemetry/telemetrytest/` |
| Local collector (`make observe`) | `deploy/otel-collector.yaml`, `docker-compose.yaml` profile `observability` |
| Behavior contract (OpenSpec): specs per capability, `make specs` validates | `openspec/specs/*/spec.md`, `openspec/config.yaml` |
| MCP server (tools over the same buses/JWT), switchable with `APP_MCPENABLED` | `internal/platform/mcpserver/`, `server.MountMCP`, `openspec/specs/mcp/` |
| Composition root, env config | `cmd/api/bootstrap/bootstrap.go` |
| Architecture enforced by the linter | `.golangci.yml` (depguard) |
| Tests per layer | `*_test.go` next to each package; Postgres ones use testcontainers |

## Observability

Off by default. Locally:

```sh
make observe                      # postgres + OpenTelemetry Collector (prints what it receives)
APP_DBMIGRATE=true APP_OTELENABLED=true OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317 go run ./cmd/api
docker compose --profile observability logs otel-collector
```

`APP_OTELEXPORTER=stdout` prints spans and metrics to the console instead. Sampling: `APP_OTELSAMPLERATIO` (0..1).
Verified against a real collector: one trace per request (HTTP → GraphQL → command/query → SQL), the caller's
`traceparent` is continued, `trace_id` appears in the request log, and the outbox relay span is *linked* to the producer's trace.

## MCP (optional)

Off by default. `APP_MCPENABLED=true` serves MCP (streamable HTTP, stateless, JSON responses) at `POST /mcp`; otherwise `/mcp` is a 404.
Tools: `register_author`, `create_course`, `get_course`, `list_courses`. Each runs the same command/query as the GraphQL operation,
so authorization lives in the handlers and errors keep the GraphQL codes (`NOT_FOUND: course not found`, `INTERNAL: internal error`).
Authenticate with the same bearer token (`make token SUB=<uuid> ROLES=admin`):

```sh
APP_MCPENABLED=true APP_DBMIGRATE=true go run ./cmd/api
curl -s localhost:8080/mcp -H "authorization: Bearer $(make -s token SUB=root ROLES=admin)" \
  -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
```

A new use case becomes an MCP tool by adding one `mcp.AddTool` in `mcpserver.NewHandler` (translate input → command/query → bus). Never reach storage from there.

## Specs (OpenSpec)

`openspec/specs/<capability>/spec.md` is the behavior contract (requirements + scenarios). Change behavior spec-first:
propose a change under `openspec/changes/<name>/` (deltas: ADDED/MODIFIED/REMOVED), `make specs`, implement, archive.
`.agents/skills/openspec-*` hold the agent workflows (`/openspec-propose`, `/openspec-apply-change`, `/openspec-archive-change`). Needs node.

## Use as a starting point

Copy only this folder; the rest of the repository is other stacks:

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel
cp -R /tmp/open-lintel/api/go <name> && cd <name> && rm -rf skills testdata && git init
```

Then rename the module:

```sh
OLD=github.com/example/hexagonal-api-skeleton; NEW=github.com/acme/orders
find . -type f \( -name '*.go' -o -name '*.yml' -o -name go.mod \) -exec sed -i.bak "s#$OLD#$NEW#g" {} + && find . -name '*.bak' -delete
go generate ./... && go mod tidy && make lint test-short
```

Then rename `mooc`/`Course`/`Author` to your domain and delete what you do not need.

## The team skills

| Skill | Use it to |
|---|---|
| `skills/go-hexagonal-api` | write new Go APIs or add code: the conventions this skeleton implements (rules, structure, checklist, common mistakes) |
| `skills/go-hexagonal-audit` | measure how far an existing Go project is from those conventions. Read-only; report with stable IDs, `file:line`, severity and effort |
| `skills/go-hexagonal-rework` | adapt an existing project in small green steps from the audit: security first, characterization tests, vertical slices, no contract changes without approval |

Install them once per machine so coding agents follow them in any project:

```sh
git clone https://github.com/Tutitoos/open-lintel ~/src/open-lintel
mkdir -p ~/.omp/agent/skills
for s in go-hexagonal-api go-hexagonal-audit go-hexagonal-rework; do
  ln -s ~/src/open-lintel/api/go/skills/$s ~/.omp/agent/skills/$s   # omp
done
# or per project, for agents that read .agents/skills:
#   ln -s ~/src/open-lintel/api/go/skills/<skill> <project>/.agents/skills/<skill>
```

`testdata/legacy-tickets/` is a synthetic legacy API with planted violations and `testdata/legacy-tickets.expected.md` is its answer key; it is a separate module, ignored by the root build, lint and CI. Use it to re-test the audit and rework skills after changing them.

Use a symlink, not a copy: this repository is the only copy of the skills, so `git pull` updates them everywhere. The skill points back to this repository as the source of truth for the code. When you change a rule, change `skills/go-hexagonal-api/SKILL.md` and the code in the same commit.

## Gotchas found while building it

- gqlgen resolves paths relative to the **current directory**: run it from `internal/platform/graphql` (the `go:generate` line does).
- gqlgen deletes helper functions you add to `*.resolvers.go`; keep helpers in `resolver.go`.
- After changing the schema, run `go generate ./...` until the tree stops changing (resolver accessors can take two passes); CI requires that fixed point.
- `testing.Short()` inside `TestMain` needs `flag.Parse()` first.
- testcontainers needs the Docker socket: on non-default setups export `DOCKER_HOST`.
- golangci-lint must be built with a Go version >= the one in `go.mod`.
- depguard reports nothing if the package does not type-check (for example an import cycle): fix compile errors first.
- Auth model: missing token ⇒ anonymous request, handlers answer `UNAUTHENTICATED` (HTTP 200); invalid/expired token ⇒ HTTP 401 from the middleware. `/health` stays public. Roles: `admin` (everything), `author` (own courses; its `sub` is the author uuid), any authenticated caller can read.
- `APP_JWTSECRET` (>= 32 bytes) is mandatory outside `APP_ENV=local`; locally an insecure dev secret is used. Issuer/audience default to `hexagonal-api`; set them to your IdP's values.
- HS256 with one shared secret is a `shortcut:` (see `jwt.go`): move to RS256/ES256 + JWKS when an external IdP signs tokens.
- depguard `files:` globs: `dir/**/*.go` does **not** match files directly in `dir`; list `dir/*.go` too. Always plant a forbidden import to prove a new rule fires (and run lint on that package alone: the full run caps at 3 identical issues).
- MCP SDK (`modelcontextprotocol/go-sdk`): a tool failure is a *result* (`isError: true`), not a Go error; return `(result, zero, nil)`. Stateless + `JSONResponse` keeps it a plain POST behind Gin, and the request context (principal, trace) reaches the tool handler unchanged.
- otelpgx records a query span only when the context already carries a recording span, so background polling (relay, gauge callbacks) creates no orphan traces; `TestPool_TracesQueriesWithoutRecordingParameters` pins it.
- Shut telemetry down **before** `pool.Close()`: the final metric flush runs the outbox gauge callback, which queries the database (`closed pool` otherwise).
- Business errors (`NOT_FOUND`, `FORBIDDEN`, …) never fail a span; only `INTERNAL` does. Metric labels are operation type, root field and outcome only; never the query text, variables or SQL parameters.
- OTel API drift: `attribute.Value.Emit` and `otelpgx.WithTrimSQLInSpanName` are deprecated (use `.String()`; trimming is the default). Pin the collector image tag (`0.167.0`).
- The outbox relay is at-least-once and a poison event blocks the queue (`shortcut:` comment in `outbox.go`): subscribers must be idempotent.
