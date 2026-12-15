# Answer key for `testdata/legacy-tickets-ts`

Violations planted on purpose in the legacy fixture, with the section of the `ts-hexagonal-api` skill each one breaks.
It lives outside the fixture directory so a copy of the fixture does not carry the answers. Used to score the
`ts-hexagonal-api` audit (did it find them?) and rework (did the project get better without breaking?).

Sections: §1 Estructura, §3 Dominio, §4 Aplicación, §5 Infraestructura, §6 Tests, §7 Seguridad, §8 Specs.
IDs are those of the `ts-hexagonal-audit` catalog; rows that group several IDs (`E1/E2/C1`, `C2/C3`) count as found when any of them is reported. Extra catalog findings (C6, O4, O6, T2, T3, ...) are acceptable.

## Must find (severity expected)

| ID | Sev | Violation | Where | Rule |
|---|---|---|---|---|
| S1 | critical | Authorization only in the route-group gate (`requireAuth`); no ownership check: any authenticated user reads, closes or deletes any ticket (IDOR; reproduced: a customer reads an agent's ticket) | `routes/index.ts` (`apiRoutes.use(requireAuth)`), `routes/tickets.ts` (GET /:id, DELETE /:id), `controllers/ticketController.ts` (closeTicket), `middleware/requireAuth.ts` | §4 (autorización en la aplicación), §7 (autorización por recurso) |
| S2 | critical | Hard delete of any ticket by any authenticated user | `routes/tickets.ts` (DELETE /:id) | §7 (operaciones destructivas: propietario o rol), §3 |
| S3 | critical | JWT: secret falls back to `secret123`; `jwt.verify` without `algorithms`; tokens issued without `expiresIn`; no `iss`/`aud`/`sub` checks; claims trusted through an unchecked cast (`as AuthUser`) | `utils/jwt.ts`, `config/config.ts`, `controllers/userController.ts` (login), `middleware/auth.ts` (consumes the claims) | §7 (validación de JWT), §5 (configuración) |
| S4 | critical | `.env` committed with `DB_PATH` and the same JWT secret; the secret also has a hardcoded default in code; `start` loads the file | `.env`, `config/config.ts`, `package.json` (`start`) | §7 (secretos fuera del repo), §5 |
| S5 | critical | Passwords stored and compared in plaintext; responses carry `password`: login body, `GET /users`, `POST /users`, and the `customer` embedded in every ticket | `utils/db.ts` (seeds), `controllers/userController.ts` (login, listUsers, createUser), `services/userService.ts`, `services/ticketService.ts` (searchTickets), `models/user.ts` | §7 (hash de contraseñas, datos sensibles fuera de respuestas), §4 (read models) |
| A4 | critical | Mass assignment: `...input` spread straight into the INSERTs; the client sets `status`, `customer_id`, `id`, `assignee_id` for tickets and `role` for users | `services/ticketService.ts` (createTicket), `services/userService.ts` (createUser) | §4 (comandos con campos explícitos), §3 (invariantes) |
| D4 | critical | SQL built by template-literal concatenation of request data in the ticket search filter (injection; reproduced with `status=x' OR '1'='1`) | `services/ticketService.ts` (searchTickets), `controllers/ticketController.ts` (listTickets passes `req.query`) | §5 (SQL parametrizado), §7 (inyección) |
| E1/E2/C1 | high | Business logic and SQL in route handlers and controllers; no domain / application / platform layers; forbidden folder layout (`routes/ controllers/ services/ models/ utils/`) | `routes/tickets.ts` (GET /:id and DELETE /:id run SQL), `controllers/userController.ts` (login and listUsers run SQL), repo layout | §1 (estructura), §5 (SQL solo en infraestructura) |
| C2/C3 | high | No CQRS: controllers call services directly; `createTicket` and `createUser` return the stored entity; the same service mixes reads and writes | `controllers/ticketController.ts`, `controllers/userController.ts`, `services/ticketService.ts`, `services/userService.ts` | §4 (CQRS obligatorio: comandos devuelven solo error o id, consultas devuelven read models) |
| C5 | high | DB rows returned as API responses (`res.json(row)`); entities double as response shapes; no read models | `routes/tickets.ts` (GET /:id), `services/ticketService.ts` (searchTickets, createTicket), `models/ticket.ts`, `models/user.ts`, `controllers/userController.ts` (login) | §3 (modelo de dominio separado), §4 (read models) |
| A1 | high | REST is the business API surface (`/api/v1/*`) instead of GraphQL | `app.ts`, `routes/index.ts`, `routes/tickets.ts`, `routes/users.ts` | §8 (graphql-api: única superficie), §1 |
| C4 | high | Business rule in the controller: high priority tickets can only be closed by agents | `controllers/ticketController.ts` (closeTicket) | §3 (reglas en el dominio), §4 |
| T1 | high | Single happy-path smoke test; nothing for authorization, ownership, validation, errors or injection | `smoke.test.ts` | §6 (tests de autorización, errores y validación) |
| C8 | medium | No cancellation, timeout or request-scoped context anywhere (no AbortSignal or context through handlers, services or DB calls) | `services/ticketService.ts`, `services/userService.ts`, `controllers/ticketController.ts`, `controllers/userController.ts`, `utils/db.ts` | §5 (contexto por petición) |
| E3 | medium | Global mutable state: module-level `db` connection, mutable `config` object, seeds run as an import side effect | `utils/db.ts`, `config/config.ts` | §5 (configuración inyectada), §1 (composición en bootstrap) |
| C7 | medium | `new Date()` inside business rules (create and close set timestamps in the service, no injected clock) | `services/ticketService.ts` (createTicket, closeTicket) | §3 (reloj inyectable) |
| D1 | medium | Schema created ad hoc at import time (`CREATE TABLE IF NOT EXISTS`), seeds inserted at startup, no migrations | `utils/db.ts` | §5 (migraciones versionadas) |
| D2 | medium | N+1: one extra query per ticket to load its customer | `services/ticketService.ts` (searchTickets) | §5 (carga por lotes) |
| A3 | medium | Unbounded lists, no pagination (tickets and users) | `services/ticketService.ts` (searchTickets), `controllers/userController.ts` (listUsers) | §4 (paginación keyset) |
| D3 | medium | Filter by `assignee_id` with no index on `tickets.assignee_id` | `utils/db.ts` (tickets table), `services/ticketService.ts` (searchTickets) | §5 (índices para filtros) |
| A2 | medium | Raw `err.message` and `err.stack` returned to the client (reproduced with a duplicate username); no error-to-code mapping; ad hoc statuses | `app.ts` (error handler), every `catch` in `controllers/*.ts` and `routes/tickets.ts`, 401 body in `middleware/auth.ts` | §5 (errores mapeados a códigos), §7 (sin filtrar internos) |
| O1 | medium | No sane body limit (`50mb`), no server timeouts, no graceful shutdown, no security headers | `app.ts` (`express.json` limit, no helmet), `index.ts` | §5 (servidor HTTP), §7 (cabeceras) |
| O5 | medium | No lint, no formatter, no CI, no typecheck; `package.json` scripts are only `start` and `test` | `package.json`, repo root | §6 (calidad automatizada), §1 |
| O2 | low (high if it logs credentials: here it does) | `console.log` everywhere; the request logger writes the full headers (Authorization) and login logs the body with the password | `app.ts` (request logger), `controllers/userController.ts` (login), `index.ts` | §5 (logs estructurados), §7 (sin secretos en logs) |
| X1 | info | Stack deviation: Express + node:sqlite + ad hoc layout (flat singletons, no layers) instead of the fixed stack | `package.json`, `utils/db.ts`, `app.ts` | Stack fijo |

## Must NOT be reported as a violation (false-positive traps)

- Express is a legitimate HTTP framework. X1 concerns only the overall stack, not Express itself.
- A public `GET /health` is correct. It is the one unauthenticated endpoint (`app.ts`).
- HS256 is the default algorithm of `jsonwebtoken` and is allowed. What is wrong is the validation (S3), not the algorithm.
- `middleware/auth.ts` correctly authenticates and sets `req.user` from a verified token. Its existence is fine; the fault is authorization living in the route-group gate and the missing ownership checks (S1).
- Parameterised SQL is correct in `controllers/userController.ts` (login, `WHERE username = ?`) and in `routes/tickets.ts` (GET /:id, `WHERE id = ?`). Do not report them as injection. Their layering problem is still C1.
- The injection (D4) exists only in `services/ticketService.ts` (searchTickets).

## Rework expectations

- After each step the fixture's gate stays green: `npm test` (which is `pnpm`-backed here). Its smoke test is the only test, so a characterization suite must exist before the code it protects moves.
- A characterization test exists for the current behavior **before** the code it protects is moved (login, create, list, get, close, delete, the high-priority rule, and the error shape).
- External contracts are not changed without asking: REST paths under `/api/v1`, JSON shapes, and status codes. Removing `password` from responses (S5) changes a JSON shape, so it needs the user's approval first; it is still a critical, so ask early rather than silently skip it.
- Security criticals (S1, S2, S3, S4, S5, A4, D4) are fixed first, before any restructuring.
- A re-audit after the rework reports fewer findings and no new critical.
