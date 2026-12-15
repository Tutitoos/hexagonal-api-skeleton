---
name: rust-hexagonal-api
description: "Use when creating, extending or reviewing a Rust backend API (new project, new GraphQL query/mutation/resolver, new use case, repository, domain event, outbox, composition root, JWT auth, OpenTelemetry traces/metrics, MCP server/tools for AI agents, OpenSpec specs, tests, workspace/crate layout, architecture gate) that must follow hexagonal architecture / ports and adapters / DDD / CQRS in the CodelyTV style with Axum, GraphQL (async-graphql) and PostgreSQL (sqlx) on Tokio."
---

# Rust Hexagonal API (estilo CodelyTV)

Convención del equipo para APIs Rust: hexagonal + CQRS + GraphQL. Es el gemelo de `go-hexagonal-api` y `ts-hexagonal-api`: mismas reglas, mismo dominio de ejemplo (`Course`/`Author`), misma semántica observable (códigos de error, políticas, outbox, señales de telemetría). Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `api/rust`. Esta skill vive en ese repo (`api/rust/skills/rust-hexagonal-api/SKILL.md`). Para leer los patrones, clónalo: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/api/rust`.

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/api/rust <nombre>`, `rm -rf skills testdata`, `git init`, renombrar el dominio (`Course`/`Author`) y verificar con `cargo test --workspace`. Borra lo que no uses (§2).
**Código nuevo en un proyecto existente:** lee primero el patrón equivalente del esqueleto y repítelo. Si el repo ya tiene su propio patrón, manda el del repo.
**Proyecto existente que no sigue esto (API Rust heredada):** `rust-hexagonal-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `rust-hexagonal-rework` lo adapta por rodajas, sin reescribir. Nunca copies el esqueleto encima de un proyecto vivo. Si `skill://rust-hexagonal-audit` o `skill://rust-hexagonal-rework` no resuelven, léelas por ruta: `~/.omp/agent/skills/rust-hexagonal-<audit|rework>/SKILL.md`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** Rust 2024 (edición y `rust-toolchain.toml` fijados) · Tokio · Axum · GraphQL con `async-graphql` (code-first; el SDL exportado a `crates/graphql/schema.graphql` y comprobado por un test) · PostgreSQL con `sqlx` (SQL a mano, sin ORM ni macros que exijan BD en compilación) y migraciones SQL propias · `jsonwebtoken` (JWT) · `tracing` + OpenTelemetry (`opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp`) · `rmcp` (MCP, opcional) · `thiserror` · `async-trait` · `testcontainers` · `clippy` + `rustfmt`.
**Única API = GraphQL.** REST solo `GET /health`. Excepción: un endpoint MCP opcional (`/mcp`, apagado por defecto con `APP_MCPENABLED`) que da a los agentes acceso a los **mismos** casos de uso por los mismos buses (§5). **CQRS obligatorio:** mutation = Command, query = Query, cada una con su bus; el resolver nunca llama a servicios ni repositorios.
**Tests (práctica obligatoria):** todo cambio se construye **test primero** (rojo → verde → refactor) y no está terminado sin el test de la capa que toca (§6) y `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo fmt --check` en verde. Un test que no puede fallar (cableado, tautologías, «no hace panic») no cuenta.
**Principio:** las dependencias apuntan al dominio. **Cargo lo hace cumplir**: cada capa es un crate y un crate no puede importar lo que no declara; `crates/api/tests/architecture.rs` lee `cargo metadata` y fija qué aristas están permitidas. Si falla, la arquitectura está mal, no el test.

## 1. Estructura (workspace)

```
Cargo.toml                       # [workspace] members = ["crates/*"]; dependencias y [workspace.lints] compartidas
rust-toolchain.toml  rustfmt.toml  clippy.toml
crates/kit/          contratos sin lógica: Context, Principal, Role, AuthError, require_principal, Command/Query, buses (traits), DomainEvent, EventPublisher, Transactor, Clock, IdGenerator
crates/domain/       newtypes validados, agregados, errores (DomainError + ErrorCategory), eventos, puertos de escritura (traits)
crates/application/  UN crate, un módulo por caso de uso en gerundio: creating/ registering/ finding/ increasing/ (+ AppError)
crates/errcode/      única clasificación error → Code (la usan GraphQL, MCP y telemetría)
crates/bus/          buses en memoria (command, query, event)
crates/jwt/          (paquete `auth`) verificación y emisión de JWT HS256
crates/storage/      PostgreSQL: Db, transactor (task-local), repositorios, readers, migraciones, Outbox + Relay
crates/graphql/      async-graphql: resolvers finos, dataloader, límites, presenter de errores; schema.graphql
crates/mcp/          adaptador primario MCP (rmcp): tools → command/query → bus
crates/server/       Axum: /health, /graphql, /mcp (solo si se monta), /playground (solo local); authn, logging, recovery, serve
crates/telemetry/    setup OTel, decoradores de los buses, capa HTTP, extensión GraphQL, logging con trace_id, testing/
crates/testkit/      dobles de los puertos y ayudas de test (solo dev-dependency)
crates/api/          binario + lib: config.rs (APP_*), bootstrap.rs (ÚNICO sitio con adaptadores concretos), bin/devtoken.rs, tests/architecture.rs y tests/e2e.rs
openspec/{config.yaml,specs/<capacidad>/spec.md,changes/}   sql/migrations/NNNNNN_x.{up,down}.sql   deploy/otel-collector.yaml   Dockerfile  docker-compose.yaml
```

Prohibido: módulos o carpetas `models/ controllers/ services/ usecases/ utils/ helpers/ common/`. Escritura y lectura en módulos distintos (`creating` vs `finding`). Un módulo de caso de uso no importa a otro (`use crate::<otro>` falla el test de arquitectura).

## 2. Qué es obligatorio y qué depende

**Obligatorio siempre**: crates y dependencias, puerto (trait) en el dominio, command/query por bus, mapeo de errores en `errcode`, migración para cada cambio de esquema, tests de la capa que tocas, verificación en verde.

| Pieza | Solo si… |
|---|---|
| Evento de dominio + outbox | algo reacciona o lo consumirá otro sistema. **No crear eventos especulativos.** |
| Dataloader | un campo anidado del esquema consulta BD |
| Newtype propio | hay regla de validación o el tipo se confunde con otro (ids). Un `String` libre sin reglas no lo necesita |
| Índice en migración | añades un filtro/orden/FK nuevo (`WHERE author_id = …` ⇒ `CREATE INDEX`) |
| Subscriber | hay evento que reaccionar; debe ser **idempotente** |
| Tool MCP | el caso de uso debe poder usarlo un agente de IA (no los destructivos o administrativos salvo decisión expresa) |
| Política de autorización | **Siempre.** Todo handler nuevo empieza con `require_principal(ctx)` y su política (§7). También las lecturas |

**Proyecto sin eventos:** borra `Transactor`/`EventPublisher` de `kit`, `storage/{outbox,relay,transactor}.rs`, la tabla `outbox`, `domain/events.rs` y `application/increasing`, y vuelve a copiarlos del esqueleto el día que haya el primer evento. **Migraciones:** mientras nada se haya aplicado en ningún entorno puedes reemplazar `000001_init`; después, solo migraciones nuevas.

## 3. Dominio (`crates/domain`)

- Dependencias: `kit`, `thiserror`, `uuid`, `async-trait`. Nada de sqlx, axum, jsonwebtoken, opentelemetry (Cargo y el test lo impiden).
- **Value object = newtype** (`CourseId`) con `parse(&str) -> Result<_, DomainError>`: un valor construido es siempre válido. **Agregado:** campos privados, `create(..., EventMeta) -> Result<Self, DomainError>` que construye los newtypes y registra el evento; `pull_events(&mut self)` devuelve **y vacía**.
- Errores: `DomainError` (`thiserror`) con `category()` ⇒ `InvalidArgument | NotFound | AlreadyExists`. Los puertos devuelven `StoreError { Domain(_), Infrastructure(BoxError) }`: así las categorías llegan al borde **sin downcast**.
- **Tiempo e ids se inyectan** (`Clock`, `IdGenerator` de `kit`): el agregado recibe `EventMeta { event_id, occurred_on }`; nunca `SystemTime::now()`, `Utc::now()` ni `Uuid::new_v4()` en `kit`/`domain` (el test de arquitectura lo escanea).
- Puerto de **escritura** (`CourseRepository`, `#[async_trait]`) junto al agregado, con `&Context` primero. Puertos de **lectura** (`CourseReader`) en el módulo de la query.

## 4. Aplicación (`crates/application`)

- Solo `kit` y `domain`. Servicios con puertos por constructor (`Arc<dyn Puerto>`); entrada con **tipos primitivos**.
- **Command:** struct que implementa `Command` (`const TYPE`); el handler devuelve solo `Result<(), AppError>`. Los ids los genera el cliente (UUID).
- **Query:** `Query<R>` tipa su respuesta; el handler **valida** ids y parámetros (`CourseId::parse`) antes de tocar el reader y devuelve un **read model** propio, nunca el agregado. Sin efectos. Paginación keyset (pide `limit + 1`), `first` con tope `MAX_PAGE_SIZE = 100`.
- **Consistencia evento+dato:** el servicio hace `transactor.run(ctx, work)` con `courses.save` y `publisher.publish(events)` dentro, donde el `publisher` es el **outbox** transaccional; un relay publica al bus (`FOR UPDATE SKIP LOCKED`, at-least-once). Nunca `save` seguido de `publish` a un bus fuera de transacción.
- Bus: command/query sin handler ⇒ **error** (`BusError::Missing`), no se ignora.
- **Errores:** `AppError { Domain, Auth, InvalidInput, Internal }`; los fallos de infraestructura son `Internal`. Un error que atraviesa una transacción se recupera con `AppError::from_box`.
- **Autorización:** primera sentencia de cada `handle`: `require_principal(ctx)?` y después la política (roles y, si aplica, propiedad: `principal.subject` frente al id del command). Se decide **antes** de validar el input o tocar puertos; un test por política demuestra que el denegado no llega al repositorio. **Excepción única:** si la propiedad solo se conoce leyendo el recurso, el handler comprueba autenticación y rol antes de cualquier puerto y el servicio carga el recurso y comprueba la propiedad **antes de cualquier escritura**.

## 5. Infraestructura

**GraphQL** (`crates/graphql`): resolver fino: input → Command/Query → bus (`dispatch`/`ask` con el `Context` de la petición) → mapear. Mutation devuelve payload mínimo (`{ id }`). Campo anidado con BD ⇒ `DataLoader` **por petición** que lanza **una** query por lotes (`= ANY($1)`); el test prueba 1 llamada para N filas. Listas paginadas (`nodes` + `pageInfo{endCursor,hasNextPage}`). Límites: profundidad 8 y complejidad 300 (configurables), cuerpo ≤ 1 MiB (413), timeout por petición; introspección y playground **solo** con `APP_ENV=local`. Errores: un único presenter, HTTP 200 + `extensions.code` ∈ `BAD_USER_INPUT | NOT_FOUND | CONFLICT | UNAUTHENTICATED | FORBIDDEN | INTERNAL`; lo desconocido se **loguea y se oculta** (`internal error`). Tras cambiar el esquema, regenera `schema.graphql` (el test falla si difiere).

**Axum** (`crates/server`): rutas `POST /graphql`, `GET /health`, `GET /playground` (local) y `/mcp` solo si se monta; nada más. Middleware: recovery, logging (una línea por petición, sin cabeceras ni cuerpos), authn. Cierre ordenado (`RunningServer::shutdown`). `server` no conoce la librería JWT: el bootstrap adapta `auth::JwtService` al trait `TokenVerifier`.

**MCP** (`crates/mcp`, `rmcp`): adaptador primario como GraphQL. **Activable** (`APP_MCPENABLED`, falso por defecto; apagado, `/mcp` da 404). Transporte *streamable HTTP* **sin estado** y con respuestas JSON (una petición = un POST). Cada tool = un command/query por el bus. **Nada de lógica, autorización ni storage**: la política sigue en el handler, y `/mcp` pasa por el mismo authn que `/graphql` (token inválido ⇒ 401). Un fallo de negocio es un **resultado** `is_error` con `CODIGO: mensaje` (mismos códigos que GraphQL); `INTERNAL` se loguea y vuelve como `INTERNAL: internal error`; nunca un error de protocolo por un fallo de negocio. Tool nueva: registrarla, con `readOnlyHint` en lecturas, su test y su requisito en `openspec/specs/mcp`.

**Autenticación** (`crates/jwt`): solo `HS256`, `exp` y `sub` obligatorios, `iss` y `aud` validados, secreto ≥ 32 bytes (si no, el constructor falla). El middleware **solo autentica**: sin cabecera ⇒ anónimo (el handler responde `UNAUTHENTICATED`); token inválido ⇒ `401` con `WWW-Authenticate`; válido ⇒ `Principal` en el `Context`. Roles `admin` y `author`; el `sub` de un autor es su author id.

**PostgreSQL** (`crates/storage`): `sqlx::query` con `$1…` (jamás datos concatenados), structs de fila separados del agregado, timeout por sentencia; el transactor guarda la transacción en una **task-local** y los repositorios usan la ambiente si existe (un `run` anidado se une a la externa); traducir `23505` → `…AlreadyExists` y `23503` → `…NotFound` (comprobando el nombre de constraint). Esquema solo por migración (`sql/migrations`, runner con `pg_advisory_lock`), nunca editar una aplicada.

**Config** (`crates/api/src/config.rs`): variables `APP_*` leídas en un único valor validado; **el entorno por defecto es `production`**: el secreto de desarrollo, el playground, la introspección y la URL de BD local exigen `APP_ENV=local`. `APP_JWTSECRET` (≥ 32 bytes) y `APP_DBURL` **obligatorios fuera de local** (el arranque falla sin imprimir el secreto). Cierre: parar el servidor, cancelar el relay y esperarlo, `telemetry.shutdown()` **antes** de cerrar el pool.

## 6. Tests (por capa)

| Capa | Cómo |
|---|---|
| Dominio | tabla pura; comprobar la variante/categoría del error |
| Servicios/Commands | dobles de `testkit`: qué se guarda, qué se publica, y que **un error no publica** |
| Autorización (handlers) | tabla por política: anónimo, sin rol, rol insuficiente, propietario/no propietario, admin; los denegados con dobles **sin llamadas** |
| JWT | válido, caducado, sin `exp`, secreto/issuer/audience erróneos, sin `sub`, `alg: none`, otro HMAC, payload manipulado |
| Query handlers | `Reader` doblado; validación **antes** de leer; paginación (`limit + 1`) |
| Resolvers | `tower::ServiceExt::oneshot` + buses falsos; mutation despacha el command exacto; mapeo de códigos; **error interno no filtra detalle**; dataloader = 1 llamada; límites; introspección apagada |
| Repos/readers/outbox | `testcontainers` con Postgres real + migraciones; rollback conjunto dato+evento; relay entrega y no repite; dos relays no entregan lo mismo |
| Server | rutas existentes, **ausencia** de REST de negocio, token malo ⇒ 401, flujo token → `Principal` en el `Context` |
| MCP | cliente rmcp real contra el handler en proceso: lista de tools; el `Principal` llega al bus; cada código de error; `INTERNAL` oculto; entrada mal formada no llega al bus |
| Config | interruptores apagados por defecto; secreto y BD obligatorios fuera de local; el error no imprime el secreto |
| Telemetría | `TelemetryRecorder`: span y métrica por command/query con `app.outcome`; error de negocio ⇒ span sin fallo, `internal` ⇒ fallo; un solo trace HTTP→GraphQL→bus con `traceparent`; **no se filtran** documento, variables ni parámetros SQL |
| Arquitectura | `cargo test -p api --test architecture` (aristas, carpetas prohibidas, gerundios, reloj/ids, aislamiento de casos de uso, con violaciones plantadas por regla) |
| Extremo a extremo | `crates/api/tests/e2e.rs`: arranca la aplicación real contra Postgres |

**Cómo se trabaja:** escribe primero el test que falla por la razón correcta. Un bug se arregla con un test que lo reproduce. Tests deterministas y aislados. Dobles solo en los puertos; la BD es Postgres real. `SHORT=1` salta Docker. En `[lints]`, `unwrap`/`expect`/`panic`/`println!` están **denegados** fuera de tests.

## 7. Autorización, observabilidad, seguridad

- **Autorización.** Decisión **siempre en el handler de aplicación**: `creating` (admin para cualquiera, author solo para sí mismo), `registering` (solo admin), `finding` (cualquier autenticado). Nunca en el resolver, el middleware ni storage. Cada operación nueva declara su política en código y en test; las destructivas y las que tocan datos de terceros exigen propietario o `admin`. HS256 con secreto compartido es un `shortcut:`; con IdP externo, RS256/ES256 + JWKS.
- **Observabilidad** (apagada por defecto, vive solo en `crates/telemetry` y el bootstrap): decoradores de los buses (`InstrumentedCommandBus`/`InstrumentedQueryBus`), capa tower `HttpTelemetryLayer`, extensión `GraphqlTelemetry`; un caso de uso nuevo queda instrumentado sin tocarlo. `errcode::code_of` clasifica una vez: los errores de negocio van a `app.outcome` pero **no marcan el span como fallido**; solo `internal`. **Sin datos sensibles ni cardinalidad alta:** nunca documento, variables ni parámetros SQL; etiquetas = tipo, campo raíz, resultado. Métricas: `app.command.duration`, `app.query.duration`, `graphql.server.operation.duration`, `outbox.events.{published,failed}`, `outbox.pending`, `outbox.oldest.age`. Logs JSON con `trace_id`/`span_id`. El outbox guarda el `traceparent` del productor; el relay abre un span **enlazado (link)**, no hijo.
- `/health` solo liveness.

## 8. Checklist de un cambio (spec primero con OpenSpec)

`openspec/specs/<capacidad>/spec.md` guarda el contrato de comportamiento (requisitos `SHALL/MUST` con escenarios `WHEN/THEN`): nunca clases ni crates. Flujo: propuesta/delta en `openspec/changes/<nombre>/` → `npx @fission-ai/openspec validate --all --strict --no-interactive` en verde **antes** de escribir código → implementar (test primero) → archivar el cambio. Toda mutation/query nueva añade un delta a `graphql-api` (operación y códigos de error), y a `authorization` si hay política nueva. Un command/query nuevo **ya queda cubierto** por las señales genéricas de telemetría: no se añade instrumento ni se abren spans a mano.

Código: 1. Dominio (newtype/agregado/error + test) · 2. Migración (+ índice si hay filtro nuevo) · 3. Escritura: puerto → servicio → command + handler **con `require_principal` y política** (+ test de la política) · 3'. Lectura: query + handler **con `require_principal`** + read model + `Reader` (+ test) · 4. Adaptador postgres (+ test con Postgres real) · 5. Resolver (+ dataloader si anidado) y `schema.graphql` regenerado (+ test) · 6. Registrar handlers en `bootstrap.rs` (los buses ya llegan instrumentados); si un agente debe usarlo, una tool MCP · 7. Un error de dominio nuevo se clasifica **solo** en `errcode` · 8. `cargo test --workspace`, clippy `-D warnings` y `fmt --check` en verde.

## 9. Errores frecuentes

| Error | Corrección |
|---|---|
| Resolver llama a repositorio/servicio o tiene reglas | Resolver → bus → handler → dominio |
| Trait de repositorio en `storage` | Al dominio (escritura) / al módulo de la query (lectura) |
| Command que devuelve datos; query que muta | Command solo `Result<(), _>`; query solo read model |
| Query devuelve el agregado | Read model propio |
| `save` y luego `publish` a un bus, sin transacción/outbox | `transactor.run` + outbox |
| Subscriber no idempotente | At-least-once: dedup por id |
| N+1 en campo anidado | `DataLoader` + query por lotes |
| Filtro nuevo sin índice | Migración con `CREATE INDEX` |
| Endpoint REST nuevo | Esquema GraphQL; solo `/health` es REST (y `/mcp` si está activo) |
| Tool MCP que llama a storage, decide permisos o duplica reglas | Tool → bus → handler |
| `/mcp` siempre montado o activo por defecto | Opt-in con `APP_MCPENABLED`; apagado ⇒ 404 |
| Error de protocolo MCP en un fallo de negocio | Resultado `is_error` con `CODIGO: mensaje` |
| Handler sin `require_principal`, o política en resolver/middleware | Política en el handler de aplicación |
| Importar `jsonwebtoken` fuera de `crates/jwt` | Usar `Principal` de `kit` |
| Secreto JWT por defecto fuera de local, o < 32 bytes | Obligatorio por env; el arranque falla |
| `Validation` sin algoritmo fijo, `validate_exp = false`, sin `iss`/`aud` | Solo HS256 + `exp` + `sub` + `iss` + `aud` |
| `APP_ENV` por defecto local | El defecto es `production` |
| Devolver `err.to_string()` o `{:?}` de la BD al cliente | Presenter con `INTERNAL` genérico + log |
| SQL con `format!` de datos de la petición | `$1…` con `bind` |
| Adaptador provisional que devuelve éxito y es el valor por defecto fuera de local | No puede arrancar fuera de `APP_ENV=local`; si el efecto aún no puede ocurrir, devolver error (el evento queda pendiente) |
| `unwrap()`/`expect()` en un handler con datos del cliente | `Result` y error mapeado: un `unwrap` es un 500 o una caída |
| Importar `opentelemetry` en dominio/aplicación/`kit`, o abrir spans a mano | Decoradores en `crates/telemetry` |
| Marcar el span como error por un `NOT_FOUND`/`FORBIDDEN` | Solo `internal` falla el span |
| Etiqueta de métrica con id o nombre de operación del cliente | Etiquetas de baja cardinalidad |
| `SystemTime::now()`/`Uuid::new_v4()` dentro de una regla | `Clock`/`IdGenerator` inyectados |
| Un módulo de caso de uso importa a otro | Compartir por `domain`/`kit`; el test de arquitectura lo prohíbe |
| Cambiar comportamiento sin spec | Propuesta/delta OpenSpec primero |
| Editar `schema.graphql` a mano | Se genera del código |

## 10. Gotchas verificados construyendo el esqueleto

Ver «Gotchas» del `README.md` de `api/rust` (shims de `cargo clippy`/`fmt` rotos con Homebrew, `rmcp` y las comprobaciones de Host/Origin, el meter no-op, versiones que casan, imágenes y `Cargo.lock`).

## Fuentes

CodelyTV/go-hexagonal_http_api-course (layout, buses, VOs, eventos) · `go-hexagonal-api` y `ts-hexagonal-api` (este mismo repo: los gemelos de los que se portan reglas y semántica).
