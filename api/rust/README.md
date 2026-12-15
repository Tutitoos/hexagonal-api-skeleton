# Rust hexagonal API skeleton

Reference skeleton of a Rust backend: hexagonal architecture, CQRS, GraphQL only, PostgreSQL, a transactional outbox, JWT authentication with authorization in the application handlers, OpenTelemetry, an opt-in MCP server and OpenSpec. It is the Rust twin of [`api/go`](../go) and [`api/ts`](../ts): same domain (`Course`, `Author`), same observable behaviour (error codes, policies, outbox semantics, telemetry signals).

The architecture is the Cargo workspace itself: every layer is a crate, and a crate cannot import what it does not declare. `crates/api/tests/architecture.rs` reads `cargo metadata` and fixes which edges are allowed.

```sh
docker compose up -d postgres
APP_ENV=local APP_DBMIGRATE=true cargo run -p api          # http://localhost:8080/playground
cargo run -p api --bin devtoken -- --sub 11111111-1111-4111-8111-111111111111 --roles admin   # dev JWT
cargo test --workspace                                      # integration tests use Docker; SHORT=1 skips them
cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all -- --check
```

## Layout

```
crates/kit          contracts without logic (Context, Principal, buses, Transactor, Clock)
crates/domain       newtypes, aggregates, errors, events, write ports
crates/application  one module per use case, in gerund form: creating registering finding increasing
crates/errcode      the one error -> code classification
crates/bus          in-memory buses
crates/jwt          (package `auth`) HS256 JWT
crates/storage      PostgreSQL: repositories, readers, transactor, migrations, outbox + relay
crates/graphql      async-graphql adapter (SDL committed in crates/graphql/schema.graphql)
crates/mcp          opt-in MCP adapter (rmcp, stateless)
crates/server       Axum: /health, /graphql, /mcp (if mounted), /playground (local)
crates/telemetry    OpenTelemetry setup, bus decorators, HTTP layer, GraphQL extension
crates/testkit      test doubles
crates/api          binary, config, composition root, architecture gate, end-to-end test
openspec/  sql/migrations/  skills/  testdata/
```

## Rules that matter

- GraphQL is the only API; REST is just `GET /health`. `/mcp` exists only with `APP_MCPENABLED=true`, behind the same JWT.
- Every handler starts with `require_principal(ctx)` and its policy; a denied caller never reaches a port.
- The default environment is `production`: the dev JWT secret, introspection, the playground and the local database URL need `APP_ENV=local`. `APP_JWTSECRET` (>= 32 bytes) and `APP_DBURL` are mandatory otherwise: the process refuses to start.
- Events are stored in the same transaction as the aggregate (outbox) and relayed at-least-once; subscribers must be idempotent.
- `unwrap`, `expect`, `panic!` and `println!` are denied outside tests by workspace lints; `unsafe` is forbidden.
- Telemetry is off by default and lives only in `crates/telemetry` and the bootstrap.

## Known limits

- HS256 with one shared secret; move to RS256/ES256 + JWKS with an external IdP.
- A poison outbox event blocks the queue behind it (`shortcut:` in the relay).
- The outbox gauges read a snapshot refreshed by the relay loop, so they lag by one interval.
- The OTLP exporter is built without TLS (HTTP only); enable the reqwest TLS feature before exporting over HTTPS.
- The MCP handler disables rmcp's Host/Origin checks (it would only accept localhost); put the service behind a gateway that validates them.
- The exported SDL equals the TS/Go schema semantically, not byte for byte (async-graphql prints built-in directives).
- Tested only against PostgreSQL 17 in a testcontainer.

## Gotchas

- Homebrew's `cargo` can lose its `clippy`/`rustfmt` shims (`cargo clippy` answers "not installed for the toolchain"); run the binaries of the toolchain directly (`cargo-clippy clippy`, `cargo-fmt fmt`) or install rustup.
- A telemetry provider without a reader logs an error for every observable gauge: the disabled `Telemetry` uses the API's no-op meter.
- Integration tests need Docker (`DOCKER_HOST=unix://…` for a non-standard socket).
- `Cargo.lock` is committed; the Docker build uses `--locked`.
