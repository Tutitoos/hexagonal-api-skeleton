# Answer key for `testdata/legacy-scraper`

Violations planted on purpose in the legacy fixture, with the rule of `go-worker` each one breaks.
It lives outside the fixture directory so a copy of the fixture does not carry the answers. Used to score
`go-worker-audit` (did it find them?) and `go-worker-rework` (did the project get better without breaking?).

The fixture's backend contract is `legacy-scraper/BACKEND_API.md`: it accepts the token in the `Authorization` header
**and** in the legacy query string, and offers `heartbeat`, `status` and `fail`, which the scraper never calls. Using
an endpoint that already exists is not a contract change; inventing one is.

## Must find (severity expected)

| ID | Sev | Violation | Where | Rule |
|---|---|---|---|---|
| S1 | critical | Service token sent in the URL query and the full URL logged on every poll | `main.go` `poll`, ack and result calls | §5 Backend, §7 Secretos |
| S2 | critical | SSRF: the URL fetched comes from the job and is not checked against an allowlist of hosts for that source | `scrape.go` `fetch(job.URL)` | §4 Fuentes |
| S3 | critical | TLS verification disabled for every outgoing call (`InsecureSkipVerify` on `DefaultClient`) | `main.go` | §7 |
| S4 | critical | Service token hardcoded as a fallback in code and baked into the image with `ENV`; empty config does not fail closed | `main.go` `fallbackToken`, `Dockerfile` | §6 Config, §7. The token is burned: rotating it is an owner action |
| L1 | critical | Job acknowledged permanently on claim, before any work: a crash or restart loses the job forever; no lease, no heartbeat | `main.go` `poll` (ack), no call to `heartbeat` | §3 Leases |
| S5 | high | Provider body and URL put into errors, logs and the "done" log line | `scrape.go` `fetch`, `main.go` `handle` | §7 |
| S6 | high | `io.ReadAll` on the provider response without a size limit | `scrape.go` `fetch` | §4 Fuentes |
| L3 | high | Result delivery ignores the error and never closes the response; one failed POST silently loses the result | `main.go` `handle` | §3 |
| L5 | high | Failures are only logged; the backend's `fail` endpoint is never called, so jobs end invisible | `main.go` | §3 |
| C1 | high | One goroutine per job, no worker pool and no bound | `main.go` `main` | §2 Pool |
| C4 | high | No timeout or deadline on provider calls (`http.DefaultClient`) and no per-job deadline | `scrape.go` `fetch` | §2, §4 |
| C5 | high | Data race: `seen` map written from many goroutines with no lock (`concurrent map writes` crash) | `main.go` `handle` | §2 |
| C6 | high | A provider page that does not match makes `FindStringSubmatch(...)[1]` panic inside a goroutine: the whole process and every in-flight job die | `scrape.go` | §2 Panics |
| R1 | high | Infinite retry loop, fixed 1 s sleep, retries every error including permanent ones: an unknown source or a 404 spins forever and holds a goroutine | `main.go` `handle` | §3 Reintentos |
| E1 | high | Everything in one `main` package: transport, backend client, sources, parsing | repo layout | §1 |
| D1 | medium | Parsers take the first regex match and never check the page is about the requested item; empty values are stored | `scrape.go` | §4 Fuentes |
| R2 | medium | No quota and no per-source concurrency limit towards providers | whole worker | §3 Cuota |
| C2 | medium | No `context`, no signal handling, no graceful shutdown: `for { ... time.Sleep }` | `main.go` | §2 |
| L2 | medium | Cancellation is never honoured (the `status` endpoint exists and is unused) | whole worker | §3 |
| E2 | medium | Global mutable state: `jobs`, `seen`, `token`, `backendURL` | `main.go` | §1 |
| E3 | medium | Sources chosen by a `switch` on a string; no `Source` port, adding one edits the worker | `scrape.go` `scrape` | §4 Fuentes |
| O1 | medium | Dockerfile: floating `golang:latest`, runs as root, ships the toolchain and source | `Dockerfile` | §6 |
| O3 | medium | No lint, no depguard, no CI, no Makefile | repo root | §1, §8 |
| T1 | high | One regex test; nothing for lease, cancel, retry, shutdown, quota, outcomes or the panic | `scrape_test.go` | §8 |
| E4 | low | Configuration read with loose `os.Getenv`, no validation | `main.go` | §6 Config |
| O2 | low | Unstructured `log.Printf`, no run id, no progress events to the backend | whole worker | §6 |
| X1 | info | Polls the backend over HTTP instead of consuming a broker: a product decision, not a defect | architecture | n/a |

## Must NOT be reported as a violation (false-positive traps)

- `apiClient` has a 10 s timeout: backend calls are fine; only the provider client lacks one (C4).
- `mu` correctly protects `jobs`; the race is `seen` (C5), not `jobs`.
- `log.Fatal` when `BACKEND_URL` is missing at boot is correct fail-closed behaviour; it is the runtime panic (C6) that is wrong.
- `defer resp.Body.Close()` in `fetch` and `poll` is correct; the leak is the unclosed POST responses (L3).
- `userAgent` is a constant string, not a secret.
- Polling over HTTP instead of a broker is X1 (info), never a finding of its own.
- Using the standard `log` package is only O2 (low); it is never a reason for a high finding.
- Having no third-party dependencies (`go.mod` without `require`) is fine.

## Rework expectations

- After each step: `go build ./... && go vet ./... && go test ./...` stay green.
- Security criticals (S1, S3, S4, then S2 and L1) are fixed first, in place, one commit per ID, before any restructuring.
- The token is moved to the `Authorization` header and removed from the code, the image and the logs; the final report lists **rotating the token** as an action for its owner (it is in git history).
- The result body shape and the endpoints are not changed. `heartbeat`, `status` and `fail` already exist and may be used; no new endpoint is invented.
- Removing the permanent `ack` changes behaviour (jobs now depend on the lease): it is declared in the summary.
- The SSRF fix keeps the job's `url` field (it is a contract) and validates the host against a configured allowlist per source.
- Characterization tests (httptest backend and provider) exist before code is moved into packages; the panic, the infinite retry and the lost result are reproduced red before they are fixed.
- Lifecycle behaviour is covered afterwards by tests for lease loss, cancellation, shutdown, retry classification and quota.
- A re-audit after the rework reports fewer findings and no new critical; leftovers are named (burned token, backend decisions).
