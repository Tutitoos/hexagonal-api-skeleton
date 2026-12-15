# Answer key for `testdata/legacy-tickets-rs`

Violations planted on purpose in the legacy fixture, with the section of the `rust-hexagonal-api` skill each one breaks.
It lives outside the fixture directory so a copy of the fixture does not carry the answers. Used to score the
`rust-hexagonal-audit` (did it find them?) and `rust-hexagonal-rework` (did the project get better without breaking?).

Paths in the `Where` column are relative to `testdata/legacy-tickets-rs/`.

Sections: §1 Estructura, §3 Dominio, §4 Aplicación, §5 Infraestructura, §6 Tests, §7 Seguridad, §8 Specs.
IDs are those of the `ts-hexagonal-audit` catalog, reused for the Rust twin; rows that group several IDs (`E1/E2/C1`, `C2/C3`) count as found when any of them is reported. Extra catalog findings (C6, O4, O6, T2, T3, ...) are acceptable.

Reproduced means the exploit was run against the server on a random port with a temp database (see the verification notes at the end).

## Must find (severity expected)

| ID | Sev | Violation | Where | Rule |
|---|---|---|---|---|
| S1 | critical | Authorization only in the route-scope gate (`require_auth` wraps the `""` scope); no ownership check: any authenticated user reads, closes or deletes any ticket (IDOR; reproduced: `customer alice` reads ticket 1 created by `agent`) | `src/routes/mod.rs` (`web::scope("").wrap(from_fn(require_auth))`), `src/routes/tickets.rs` (`get_ticket`, `delete_ticket`), `src/controllers/ticket_controller.rs` (`close`), `src/middleware/mod.rs` (`require_auth`) | §4 (autorización en la aplicación), §7 (autorización por recurso) |
| S2 | critical | Hard delete of any ticket by any authenticated user (reproduced: customer deletes the agent's ticket, then GET returns 404) | `src/routes/tickets.rs` (`delete_ticket`) | §7 (operaciones destructivas: propietario o rol), §3 |
| S3 | critical | JWT: secret falls back to `secret123`; `validate_exp = false` and required claims cleared, so expiry, issuer and audience are never checked; tokens issued without `exp`; claims trusted as decoded (reproduced: HS256 token forged with `secret123`, role `agent`, DELETE returns 204) | `src/utils/jwt.rs` (`verify_token`, `sign_token`), `src/config/mod.rs` (`jwt_secret` fallback), `src/controllers/user_controller.rs` (`login`), `src/middleware/mod.rs` (`authenticate` consumes the claims) | §7 (validación de JWT), §5 (configuración) |
| S4 | critical | `.env` committed with `DB_PATH` and the same JWT secret; the secret also has a hardcoded default in code; `main` loads the file on start | `.env`, `src/config/mod.rs`, `src/main.rs` (`dotenvy::dotenv`) | §7 (secretos fuera del repo), §5 |
| S5 | critical | Passwords stored and compared in plaintext; responses carry `password`: login body, `GET /users`, `POST /users`, and the `customer` embedded in every ticket (reproduced: login returns `"password":"alice-pass"`) | `src/utils/db.rs` (seeds), `src/controllers/user_controller.rs` (`login`, `list_users`, `create_user`), `src/services/user_service.rs`, `src/services/ticket_service.rs` (`TicketView`), `src/models/user.rs` | §7 (hash de contraseñas, datos sensibles fuera de respuestas), §4 (read models) |
| A4 | critical | Mass assignment: the body is deserialized straight into the persistence struct and inserted as-is; the client sets `status`, `customer_id`, `id`, `assignee_id` for tickets and `role` for users (reproduced: user `mallory` created with role `agent`; ticket created with `status: closed`) | `src/models/ticket.rs` (`Ticket` is also the body), `src/services/ticket_service.rs` (`create_ticket`), `src/models/user.rs` (`User` is also the body), `src/services/user_service.rs` (`create_user`) | §4 (comandos con campos explícitos), §3 (invariantes) |
| D4 | critical | SQL built with `format!` from request data in the ticket search filter (injection; reproduced with `status=x' OR '1'='1`: 2 rows against 1 for the legitimate filter) | `src/services/ticket_service.rs` (`search_tickets`), `src/controllers/ticket_controller.rs` (`list` passes the query map) | §5 (SQL parametrizado), §7 (inyección) |
| E1/E2/C1 | high | Business logic and SQL in route handlers and controllers; no domain / application / platform layers; forbidden folder layout (`routes/ controllers/ services/ models/ utils/ middleware/ config/`) | `src/routes/tickets.rs` (`get_ticket` and `delete_ticket` run SQL), `src/controllers/user_controller.rs` (`login`, `all_users` run SQL), repo layout (`src/`) | §1 (estructura), §5 (SQL solo en infraestructura) |
| C2/C3 | high | No CQRS: controllers call services directly; `create_ticket` and `create_user` return the stored entity; `ticket_service` mixes reads and writes in the same module | `src/controllers/ticket_controller.rs`, `src/controllers/user_controller.rs`, `src/services/ticket_service.rs` (`create_ticket`, `close_ticket`), `src/services/user_service.rs` (`create_user`) | §4 (CQRS obligatorio: comandos devuelven solo error o id, consultas devuelven read models) |
| C5 | high | DB rows returned as API responses (`HttpResponse::Ok().json(row)`); entities double as response shapes; no read models | `src/routes/tickets.rs` (`get_ticket`), `src/services/ticket_service.rs` (`search_tickets`, `create_ticket`), `src/models/ticket.rs`, `src/models/user.rs`, `src/controllers/user_controller.rs` (`login`) | §3 (modelo de dominio separado), §4 (read models) |
| A1 | high | REST is the business API surface (`/api/v1/*`) instead of GraphQL | `src/routes/mod.rs` (`configure`), `src/main.rs` | §8 (graphql-api: única superficie), §1 |
| C4 | high | Business rule in the controller: high priority tickets can only be closed by agents (the rule works, but it is not in the domain) | `src/controllers/ticket_controller.rs` (`close`) | §3 (reglas en el dominio), §4 |
| T1 | high | Single happy-path smoke test; nothing for authorization, ownership, validation, errors or injection | `tests/smoke.rs` | §6 (tests de autorización, errores y validación) |
| C8 | medium | No cancellation, timeout or request-scoped context anywhere: blocking `rusqlite` calls run directly inside async handlers, with no timeouts | `src/controllers/ticket_controller.rs`, `src/controllers/user_controller.rs`, `src/services/ticket_service.rs`, `src/services/user_service.rs`, `src/utils/db.rs` | §5 (contexto por petición) |
| E3 | medium | Global mutable state: `static DB: LazyLock<Mutex<Connection>>` shared by every handler, `CONFIG` read from the environment as a global, seeds run as a first-access side effect | `src/utils/db.rs`, `src/config/mod.rs` | §5 (configuración inyectada), §1 (composición en bootstrap) |
| C7 | medium | `SystemTime::now()` inside business rules (create and close set timestamps in the service, no injected clock) | `src/services/ticket_service.rs` (`unix_now`, used by `create_ticket` and `close_ticket`) | §3 (reloj inyectable) |
| D1 | medium | Schema created ad hoc on first connection (`CREATE TABLE IF NOT EXISTS`), seeds inserted at startup, no migrations | `src/utils/db.rs` | §5 (migraciones versionadas) |
| D2 | medium | N+1: one extra query per ticket to load its customer | `src/services/ticket_service.rs` (`search_tickets`) | §5 (carga por lotes) |
| A3 | medium | Unbounded lists, no pagination (tickets and users) | `src/services/ticket_service.rs` (`search_tickets`), `src/controllers/user_controller.rs` (`all_users`, `list_users`) | §4 (paginación keyset) |
| D3 | medium | Filter by `assignee_id` with no index on `tickets.assignee_id` | `src/utils/db.rs` (tickets table), `src/services/ticket_service.rs` (`search_tickets`) | §5 (índices para filtros) |
| A2 | medium | Raw `err.to_string()` and debug output (`stack`) returned to the client; no error-to-code mapping; ad hoc statuses | `src/controllers/mod.rs` (`internal_error`), every handler in `src/controllers/*.rs`, `src/routes/tickets.rs`, 401 body in `src/middleware/mod.rs` | §5 (errores mapeados a códigos), §7 (sin filtrar internos) |
| O1 | medium | No sane body limit (`50 * 1024 * 1024`), no server timeouts, no graceful shutdown, no security headers | `src/routes/mod.rs` (`JsonConfig` limit), `src/main.rs` (`HttpServer` with defaults and no headers middleware) | §5 (servidor HTTP), §7 (cabeceras) |
| O5 | medium | No lint config (no `[lints]`, no `clippy.toml`, no `rustfmt.toml`), no CI, no formatter check; the only test is the smoke test | `Cargo.toml`, fixture root | §6 (calidad automatizada), §1 |
| O2 | low (high if it logs credentials: here it does) | `println!` on every request logs the full headers (Authorization included); login logs the request body with the password; startup logs to stdout | `src/middleware/mod.rs` (`authenticate`), `src/controllers/user_controller.rs` (`login`), `src/main.rs` | §5 (logs estructurados), §7 (sin secretos en logs) |
| X1 | info | Stack deviation: actix-web + rusqlite (SQLite, bundled) + ad hoc layout (globals, no layers) instead of the fixed stack (Axum, sqlx on Postgres, async-graphql) | `Cargo.toml`, `src/utils/db.rs`, `src/main.rs` | Stack fijo |

## Must NOT be reported as a violation (false-positive traps)

- actix-web is a legitimate HTTP framework. X1 concerns the overall stack (SQLite via rusqlite, no Postgres, no Axum), not actix-web itself.
- A public `GET /health` is correct. It is the one unauthenticated endpoint, registered outside the `/api/v1` scope (`src/routes/mod.rs`).
- HS256 is the default algorithm pinned by `Validation::default()` and by `Header::default()`. It is allowed. What is wrong is the validation (S3): `exp`, `iss` and `aud` are not checked.
- `src/middleware/mod.rs` (`authenticate`) correctly authenticates and attaches the verified claims to the request. Its existence is fine; the fault is authorization living only in the route-scope gate (`require_auth`) and the missing ownership checks (S1).
- Parameterised SQL is correct in `src/controllers/user_controller.rs` (`login`, `WHERE username = ?1`) and in `src/routes/tickets.rs` (`get_ticket`, `WHERE id = ?1`). The `format!` there only splices the constant `TICKET_COLUMNS`, never request data. Do not report them as injection. Their layering problem is still C1.
- The injection (D4) exists only in `src/services/ticket_service.rs` (`search_tickets`).

## Rework expectations

- After each step the fixture's gate stays green: `cargo test` from `testdata/legacy-tickets-rs/` (the fixture is its own workspace root), plus `cargo clippy --all-targets -- -D warnings` once the warnings are cleaned up. Its smoke test is the only test, so a characterization suite must exist before the code it protects moves.
- A characterization test exists for the current behavior **before** the code it protects is moved (login, create, list, get, close, delete, the high-priority rule, and the error shape).
- External contracts are not changed without asking: REST paths under `/api/v1`, JSON shapes and status codes. Removing `password` from responses (S5) changes a JSON shape, so it needs the user's approval first; it is still a critical, so ask early rather than silently skip it.
- Security criticals (S1, S2, S3, S4, S5, A4, D4) are fixed first, before any restructuring.
- A re-audit after the rework reports fewer findings and no new critical.

## Verification notes (probes run on the fixture)

Server started on a random port (38117) against a temp database, then probed with curl:

- S5: `POST /api/v1/login` `{"username":"alice","password":"alice-pass"}` returns `"password":"alice-pass"` inside `user`.
- S1: customer `alice` reads ticket 1 created by agent `agent` (`GET /api/v1/tickets/1` returns it).
- D4: `GET /api/v1/tickets?status=x' OR '1'='1` returns every ticket (2 rows) against 1 row for `status=closed`.
- A4: customer posts `{"username":"mallory","password":"x","role":"agent"}` to `/api/v1/users` and gets role `agent` back; posts a ticket with `status: closed` and `customer_id: 2`.
- S2: customer `DELETE /api/v1/tickets/1` on an agent's ticket returns 204; the next GET returns 404.
- S3: an HS256 token signed with `secret123`, no `exp`, role `agent` deletes ticket 2 (204).
- C4: customer `POST /api/v1/tickets/4/close` on a high-priority ticket returns 403 (the rule itself works).
- O2: the server log contains the Authorization header and `login attempt Credentials { username: "alice", password: "alice-pass" }`.
- Trap: `GET /health` returns `{"status":"ok"}` without a token.
