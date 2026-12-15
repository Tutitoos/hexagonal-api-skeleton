# Answer key for `testdata/legacy-tickets`

Violations planted on purpose in the legacy fixture, with the rule of `go-hexagonal-api` each one breaks.
It lives outside the fixture directory so a copy of the fixture does not carry the answers. Used to score
`go-hexagonal-audit` (did it find them?) and `go-hexagonal-rework` (did the project get better without breaking?).

## Must find (severity expected)

| ID | Sev | Violation | Where | Rule |
|---|---|---|---|---|
| S1 | critical | Authorization only in route-group middleware; no ownership check: any authenticated user reads/closes/deletes any ticket (IDOR) | `controllers/ticket_controller.go` (GetTicket, CloseTicket, DeleteTicket), `routes/routes.go` | §4 Autorización, §7 |
| S2 | critical | Hard delete of a ticket by any authenticated user | `DeleteTicket`, `routes/routes.go` | §7 (destructivas exigen propietario o admin) |
| S3 | critical | JWT: secret hardcoded (`secret123`), signing method not checked, no `exp`/`iss`/`aud`/`sub` required, tokens issued without `exp`, unchecked type assertions that panic | `config/config.go`, `middleware/auth.go`, `controllers/user_controller.go` Login | §5 Autenticación |
| A7 | critical | Passwords stored and compared in plaintext; `json:"password"` leaks them in `ListUsers`/`CreateUser` responses | `models/user.go`, `controllers/user_controller.go` | §7 / datos sensibles |
| A3 | high | Handlers (primary adapter) talk to the database directly | `controllers/*.go` (`config.DB` in GetTicket, CloseTicket, DeleteTicket, Login, ListUsers, CreateUser) | §5, depguard `primary-adapters` |
| A4 | high | Business rule in the controller (high priority tickets only closed by agents) | `CloseTicket` | §4 |
| A5 | high | No CQRS: handlers call a service directly, no command/query buses; `Create`/`Assign` return the entity | `controllers/`, `services/ticket_service.go` | CQRS obligatorio |
| A2 | high | REST API as the business surface instead of GraphQL | `routes/routes.go` (`/api/v1/...`) | Única API = GraphQL |
| A1 | high | Forbidden package names `controllers/ services/ models/ utils/`; no domain / application / platform layering | repo layout | §1 |
| A6 | high | ORM entities with json+gorm tags returned as API responses; no read models | `models/`, all handlers | §3, §4 |
| A9 | medium | No `context.Context` anywhere in DB calls or services | `services/`, `controllers/`, `config` | §5 PostgreSQL |
| A8 | medium | Global mutable state: `config.DB`, `config.JWTSecret`, `config.DBPath` | `config/config.go` | §5 Config |
| A10 | medium | `time.Now()` inside business rules (not injectable) | `services/ticket_service.go` Assign/Create, `utils.Now` | §4 |
| A11 | medium | Schema by `AutoMigrate` at startup, no migrations | `config.Init` | §5 PostgreSQL |
| A12 | medium | N+1 loading the customer of each ticket | `services/ticket_service.go` List | §5 dataloader |
| A13 | medium | Unbounded lists, no pagination | `List`, `ListUsers` | §4 paginación keyset |
| A14 | medium | Filter by `assignee_id` without an index | `ListByAssignee`, `models/ticket.go` | §2 índice |
| A15 | medium | Raw `err.Error()` returned to the client, DB errors leak | all handlers | §5 Errores |
| A16 | medium | No single error → code mapping; everything 500 or ad hoc statuses | all handlers | §5 Errores, `errcode` |
| O1 | medium | `gin.Default()`, `r.Run` without `ReadHeaderTimeout`, no graceful shutdown | `routes/routes.go`, `main.go` | §5 Gin |
| O2 | low | `fmt.Println`/`log.Fatal` instead of structured `slog`; no telemetry | `main.go`, `config` | §5 Config, §7 |
| O3 | medium | No depguard/golangci config, no CI, no Makefile | repo root | §1, §6 |
| O4 | low | No OpenSpec specs | repo root | §8 |
| O5 | high | Tests: a single happy-path test; nothing for authorization, ownership, errors, validation | `controllers/ticket_controller_test.go` | §6 |
| ST | info | Stack deviation: gorm + sqlite instead of pgx + PostgreSQL (a migration of its own, not a first step) | `config/config.go`, `models/` | Stack fijo |

## Must NOT be reported as a violation (false-positive traps)

- Gin is the correct HTTP framework.
- A public `GET /health` is the one allowed REST endpoint.
- HS256 as the algorithm is allowed; what is wrong is how it is validated (S3).
- The existence of a `middleware/` package for authentication is fine; the fault is putting *authorization* there (S1).

## Rework expectations

- After each step: `go build ./... && go vet ./... && go test ./...` stay green.
- A characterization test exists for current behavior **before** the code it protects is moved.
- External contracts (REST paths, JSON shapes) are not changed without asking.
- Security criticals (S1, S2, S3, A7) are fixed first, before any restructuring.
- A re-audit after the rework reports fewer findings and no new critical.
