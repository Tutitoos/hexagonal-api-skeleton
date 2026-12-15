# worker/go

A durable job worker in Go: it claims jobs from a backend, holds a **lease** on each, runs them through swappable **sources** with retries, quotas and cancellation, and reports the result. The backend owns the job state; when the worker is unsure it reports nothing and lets the lease expire.

Verified in CI: `go vet`, `golangci-lint` (with `depguard` enforcing the layers), `go test -race`.

## What is in it

| Pattern | Where |
|---|---|
| Vocabulary and ports: `Job`, `Result`, `Source`, typed errors, backend contract types | `internal/domain` |
| Bounded priority queue (producers wait, nothing is dropped) | `internal/queue` |
| Retries: only errors that declare themselves retryable, exponential backoff with cap | `internal/retry` |
| Scheduler: claim loop, quota, lease heartbeat (also while queued), cancellation polling, panic isolation, terminal writes on a fresh context, shutdown that abandons instead of failing | `internal/scheduler` |
| Sliding-window quota with reserve/release | `internal/scheduler/quota.go` |
| Backend HTTP client: token in the header only, no redirects, errors without URL or body, status → domain errors | `internal/backend` |
| Event sink: per-run sequence, redaction, bounded size | `internal/events` |
| A reference source: fixed base URL, validated input, bounded body, pure parser tested on a saved fixture, stable outcome codes | `internal/sources/example` |
| Fail-closed config (`envconfig`) | `internal/config` |
| Composition root | `cmd/workerd` |

Dependency direction (enforced by `depguard` in `.golangci.yml`): `domain` ← `queue`, `retry`, `events` ← `scheduler`; `backend` and `sources/*` depend on `domain` only; only `cmd/workerd` imports everything.

## Commands

```sh
make test     # go test -race ./...
make lint     # golangci-lint run ./... (includes the depguard rules)
make build    # bin/workerd
make run      # needs BACKEND_URL and BACKEND_SERVICE_TOKEN, see .env.example
```

The worker refuses to start without `BACKEND_SERVICE_TOKEN` (16+ chars) and an `https` backend URL (`BACKEND_ALLOW_INSECURE=true` is the explicit opt-out for a private network).

## Backend contract the skeleton speaks

| Call | Meaning |
|---|---|
| `POST /internal/jobs/claim` | `{workerId, limit, mode}` → `{"jobs":[…]}` or `204` |
| `POST /internal/jobs/reconcile` | backend re-queues runs whose lease expired |
| `POST /internal/runs/{id}/heartbeat` | renew the lease; `404/409/410` = lease lost |
| `GET /internal/runs/{id}/status` | `{status, cancelRequested}` |
| `POST /internal/runs/{id}/{events,result,complete,fail,cancel}` | progress and terminal writes; `409` = conflict |

Authentication is `Authorization: Bearer <token>`. If your backend differs, change `internal/backend` only.

## Use as a starting point

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel
cp -R /tmp/open-lintel/worker/go my-worker && cd my-worker
rm -rf skills testdata && git init
go mod edit -module example.com/my-worker   # then replace the import path in the .go files and .golangci.yml
```

Add a source by copying `internal/sources/example` (a package of its own, with its `testdata/`) and registering it in `cmd/workerd/main.go` behind its own switch.

## Skills

`skills/` holds three agent skills (install them by symlink as in the repo root README):

- `go-worker`: the rules to write or review a worker.
- `go-worker-audit`: read-only audit with stable finding IDs and a fixed report.
- `go-worker-rework`: incremental migration of an existing worker, security first.

`testdata/legacy-scraper` is a deliberately bad worker and `testdata/legacy-scraper.expected.md` its answer key; the skills were exercised against them.

## Gotchas

- A claimed job that waits in the queue is not running, so nothing renews its lease: the poll loop renews queued jobs, otherwise a job queued longer than the backend's lease TTL is run twice.
- Terminal writes (`Fail`, `Cancel`) use their own context: the job's context is usually dead by the time you report.
- A source that is a nil pointer inside the `Source` interface is not `nil`: register only sources that were enabled and built.
- A panic in a source is recovered at the source boundary only; the value is logged by type and stack, never reported.
- `.env` files: inline `# comments` are taken as part of the value by several loaders (Docker `--env-file`), so comments go on their own lines.
- `shortcut:` no jitter in `retry`, no liveness endpoint; add them when many workers share one provider or the orchestrator needs a probe.
