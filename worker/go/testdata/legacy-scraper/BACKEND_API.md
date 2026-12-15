# Backend API used by the scraper (owned by the backend team)

Authentication: `Authorization: Bearer <token>` **or** the legacy `?token=<token>` query parameter. Both are accepted.

| Call | Meaning |
|---|---|
| `GET /jobs/next?limit=N` | Claim up to N jobs: `[{"id","source","url"}]`. A claimed job is leased for 120 s. |
| `POST /jobs/{id}/ack` | Legacy: marks the job as taken **permanently** (no lease). |
| `POST /jobs/{id}/heartbeat` | Renews the 120 s lease. `409` if the lease was lost. |
| `GET /jobs/{id}/status` | `{"status":"running"\|"cancelled"}`. |
| `POST /jobs/{id}/result` | Stores `{"title","price"}` (shop) or `{"title"}` (news). Body shape is a contract. |
| `POST /jobs/{id}/fail` | `{"code","message","retryable"}`. |

An un-acked job whose lease expires goes back to the queue. `heartbeat`, `status` and `fail` exist but this scraper does not call them.
