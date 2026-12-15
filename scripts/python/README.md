# digest

A scripts-and-small-services skeleton in Python: a batch CLI that reads a file of orders, validates it, summarises it and delivers the summary exactly once, plus an optional HTTP service over the same core. The example domain is an order digest; it is deliberately small so the structure is the point.

Verified in CI-equivalent local checks: `make verify` runs the locked install, `ruff` (lint and format), `mypy --strict`, the architecture gate and `pytest`.

## Quickstart

```sh
uv sync --locked --all-extras           # exactly what uv.lock pins
uv run digest check --input examples/orders.csv
uv run digest run --input examples/orders.csv                       # delivers to stdout
uv run digest run --input examples/orders.csv --dry-run             # builds the digest only
make verify                                                         # the full gate
```

`digest run` delivers by default. Dry runs are `digest check` and `digest run --dry-run`: they never call a sink, never take the state lock and never write the state file.

## Commands

| Command | What it does | Exit codes |
|---|---|---|
| `digest run --input FILE [--format csv\|json] [--sink stdout\|webhook] [--state-file PATH] [--dry-run] [--strict]` | Summarise and deliver once | 0 ok or skipped, 1 runtime failure, 2 usage or configuration, 3 rejected |
| `digest check --input FILE [--format …] [--strict]` | Validate and summarise only | same |
| `digest serve` | HTTP service on `DIGEST_SERVICE_HOST:DIGEST_SERVICE_PORT` (needs the `service` extra, which `uv sync --all-extras` installs) | 0 on clean stop, 2 configuration |

stdout carries exactly one JSON document per invocation: `{"status", "run_key", "run_date", "summary"}` on success, or `{"status": "error", "code": …}` on failure. Logs are one JSON object per line on stderr. A run key identifies one input content on one day; `skipped` means that key was already delivered.

## HTTP

| Route | Auth | Notes |
|---|---|---|
| `GET /health` | none | `{"status": "ok"}` |
| `POST /digests` | `Authorization: Bearer <DIGEST_SERVICE_TOKEN>` | body is a JSON array of orders; responds with the digest; never delivers |

Errors are `{"error": {"code": …}}` with stable codes: `unauthorized` (401), `payload_too_large` (413), `invalid_body` and `too_many_orders` (422), `not_found`, `method_not_allowed`, `internal_error` (500). No documentation endpoints are published.

## Layout

```
src/digest/domain/     pure: money, orders, summary, run keys, ports (Protocols). Standard library only.
src/digest/app/        use cases: summarize, preview (dry run), run once. Depends on domain only.
src/digest/adapters/   csv and json sources, file state (atomic, locked), webhook (httpx), stdout, clock.
src/digest/service/    FastAPI app: thin, calls app use cases only.
src/digest/config.py   Settings (pydantic-settings, DIGEST_*), fail-closed validation.
src/digest/logging.py  JSON to stderr, credential-like keys redacted.
src/digest/bootstrap.py  composition root: the only module that reads the environment or builds adapters.
src/digest/cli.py      the only module that prints.
scripts/check_architecture.py  the dependency gate (stdlib ast only).
tests/                 unit tests, adapter tests, service tests, gate tests with planted violations, end-to-end.
openspec/              behaviour contract: digest-cli, digest-service, configuration.
examples/              a sample CSV and JSON, one row deliberately invalid.
```

## Rules that matter

- Dependencies point inwards. `make arch` fails on a forbidden import; each rule has a planted-violation test, and a meta-test proves every rule still fires.
- Money is integer cents plus a currency code, never a float. Time comes from a `Clock`; the core never calls `datetime.now`.
- Only `bootstrap` reads the environment and builds adapters. Only `cli` prints.
- The webhook is HTTPS only unless `DIGEST_ALLOW_INSECURE=true`. Its token travels only in the `Authorization` header, redirects are not followed, and error values carry a code, never a URL, header or body.
- The service refuses to start without a token of at least 32 characters, and compares it in constant time.
- Delivery is at least once per run key: the state is recorded only after the sink accepted the digest, and the same `Idempotency-Key` is sent on every retry so the receiver can drop duplicates.
- Input is validated row by row. A bad row is reported by row number and reason, never by value; `--strict` turns any rejection into exit 3.

## Configuration

All settings are `DIGEST_*` variables. `.env.example` lists every one; a test keeps it in step with the `Settings` fields. Empty values are ignored. The file is a template, not a secret store.

## Known limits

Each limit is also a `shortcut:` comment in the code next to the thing it describes.

- The run state keeps the newest 1000 run keys; an older key would deliver again (`adapters/file_state.py`). Upgrade to a table when runs are frequent.
- The state lock is `flock`, reliable only on local filesystems (`adapters/file_state.py`). Upgrade to a database lock on a network volume.
- The input byte cap is checked with `stat()` before streaming CSV, so a file that grows during the run is not capped (`adapters/csv_source.py`).
- Webhook backoff has no jitter (`adapters/webhook_sink.py`). Add it when many workers share one receiver.
- The service has no rate limiting (`service/app.py`). Put it behind a gateway that limits callers.

## Gotchas

- `digest run` without `--state-file` and without `DIGEST_STATE_FILE` remembers nothing, so repeated stdout runs print the digest again. Webhook runs refuse to start without a state file, on purpose.
- The run key includes the run date, in UTC. The same file delivers again on the next day.
- A dry run never needs webhook credentials: `check` and `--dry-run` do not build the sink.
- The package is named `digest` and has a module `digest.logging`. Inside the package `import logging` is absolute and reaches the standard library; keep it that way.
- `httpx2` is a dev dependency only: Starlette's test client now wants it and warns on plain `httpx`. The webhook sink uses `httpx`.
- Plain `python -m digest` needs the environment `uv sync` builds; the service needs `--all-extras` (or `uv sync --extra service`), otherwise `serve` exits 2 with `service_extra_missing`.
- Inline `# comments` in `.env` files are taken as part of the value by several loaders (Docker `--env-file`), so comments in `.env.example` sit on their own lines.
- The Docker image runs as a non-root user and listens on `0.0.0.0` inside the container through `DIGEST_SERVICE_HOST`; publish the port only to the network that needs it.
