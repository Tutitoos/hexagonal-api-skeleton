---
name: ts-hexagonal-api
description: "Use when creating, extending or reviewing a TypeScript backend API (new project, new GraphQL query/mutation/resolver, new use case, repository, domain event, outbox, composition root, JWT auth, OpenTelemetry traces/metrics, MCP server/tools for AI agents, OpenSpec specs, tests, folder layout, architecture gate) that must follow hexagonal architecture / ports and adapters / DDD / CQRS in the CodelyTV style with Hono, GraphQL (graphql-yoga, schema-first) and PostgreSQL (pg) on Node."
---

# TypeScript Hexagonal API (estilo CodelyTV)

Convención del equipo para APIs TypeScript: hexagonal + CQRS + GraphQL. Es el gemelo de `go-hexagonal-api`: mismas reglas, mismo dominio de ejemplo, misma semántica observable (códigos de error, políticas, outbox, señales de telemetría). Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `api/ts`. Esta skill vive en ese repo (`api/ts/skills/ts-hexagonal-api/SKILL.md`): no hay otra copia. Para leer los patrones, clónalo: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/api/ts` (o lee el código directamente si ya trabajas dentro de una copia).

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/api/ts <nombre>`, `rm -rf skills testdata`, `git init`, renombrar el dominio (`Course`/`Author`) y verificar con `pnpm install && pnpm verify`. Borra lo que no uses (§2).
**Código nuevo en un proyecto existente:** lee primero el patrón equivalente del esqueleto y repítelo. Si el repo ya tiene su propio patrón para algo, manda el del repo.
**Proyecto existente que no sigue esto (API TypeScript heredada):** `ts-hexagonal-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `ts-hexagonal-rework` lo adapta por rodajas, sin reescribir. Nunca copies el esqueleto encima de un proyecto vivo. Si `skill://ts-hexagonal-audit` o `skill://ts-hexagonal-rework` no resuelven (skill instalada hace un momento), léelas por ruta: `~/.omp/agent/skills/ts-hexagonal-<audit|rework>/SKILL.md`, o `api/ts/skills/ts-hexagonal-<audit|rework>/SKILL.md` en el repo `open-lintel`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** Node ≥ 25 ejecutando TypeScript directamente (sin paso de build; solo sintaxis borrable) · Hono + `@hono/node-server` · GraphQL con `graphql-yoga` y `graphql-codegen` (schema-first) · PostgreSQL con `pg` (SQL a mano, sin ORM) y migraciones SQL propias · `zod` (config y entrada de MCP) · `jose` (JWT) · `pino` · `@opentelemetry/*` · `@modelcontextprotocol/sdk` (opcional) · `vitest` + `@testcontainers/postgresql` · `oxlint` + `oxfmt` · `pnpm`.
**Única API = GraphQL.** REST solo `GET /health`. Excepción: un endpoint MCP opcional (`POST /mcp`, apagado por defecto con `APP_MCPENABLED`) que da a los agentes acceso a los **mismos** casos de uso por los mismos buses (§5). **CQRS obligatorio:** mutation = Command, query = Query, cada una con su bus; el resolver nunca llama a servicios ni repositorios.
**Observabilidad:** OpenTelemetry (trazas + métricas, OTLP) integrada y apagada por defecto; vive solo en `platform/` (§7). **Especificación:** OpenSpec (`openspec/`), spec primero para todo cambio de comportamiento (§8).
**Tests (práctica obligatoria):** todo cambio se construye **test primero** (rojo → verde → refactor) y no está terminado sin el test de la capa que toca (§6) y `pnpm verify` en verde. Una feature sin test, o un test que no puede fallar (solo comprueba cableado, tautologías, que no lanza), no cuenta. Los tests prueban comportamiento observable y bordes (errores, denegaciones, límites), no la implementación.
**Principio:** las dependencias apuntan al dominio. Lo hace cumplir la puerta de arquitectura (`pnpm arch:check`, `scripts/gates/check-architecture.ts`), no tu memoria: si falla por un import, la arquitectura está mal, no la puerta.

## 1. Estructura

```
src/main.ts                     # señales → AbortController → run(config, signal)
src/bootstrap/                  # config (zod, APP_*) y composición: ÚNICO sitio con `new` de adaptadores
src/kit/                        # contratos sin lógica: context (Context, Principal), auth, command, query, event, transaction, clock
src/domain/                     # DOMINIO: value objects (strings «branded»), agregados, errores, eventos, puertos de escritura; index.ts es su API
src/<gerundio>/                 # APLICACIÓN, una carpeta por caso de uso: creating/ registering/ finding/ increasing/ …
src/platform/                   # INFRAESTRUCTURA
  graphql/  schema/*.graphql  generated/ (codegen, commiteado)  resolvers  dataloader  presenter de errores  límites
  server/   Hono: /graphql, /health, /mcp (solo si se monta), /playground (solo local); middleware recovery, logging, authn
  mcpserver/ adaptador primario MCP: tools → command/query → bus (sin storage, sin reglas)
  auth/     jwt.ts: verificación (y emisión para dev/tests) de JWT HS256 con jose
  storage/postgres/  pool, transactor (AsyncLocalStorage), repositorios, readers, outbox + relay, migrate
  bus/      buses en memoria
  errcode/  única clasificación error→código (la usan el presenter GraphQL, MCP y la telemetría)
  telemetry/ setup, decoradores de los buses, middleware HTTP, plugin GraphQL, mixin de pino, telemetrytest/
src/testing/                    # helpers solo para tests
openspec/{config.yaml,specs/<capacidad>/spec.md,changes/}   # contrato de comportamiento
sql/migrations/NNNNNN_x.{up,down}.sql
deploy/otel-collector.yaml  Dockerfile  docker-compose.yaml  .github/workflows/ci.yaml
scripts/gates/check-architecture.ts  scripts/devtoken.ts
```

Prohibido: carpetas `models/ controllers/ services/ usecases/ utils/ helpers/ common/` y cualquier carpeta de primer nivel que no sea una capa o un gerundio. Escritura y lectura en carpetas distintas (`creating/` vs `finding/`). Imports relativos con extensión `.ts`; los casos de uso importan el dominio **solo por `../domain/index.ts`**.

## 2. Qué es obligatorio y qué depende

Antes de añadir nada, decide con esta tabla. **Obligatorio siempre**: capas y dependencias, puerto en el dominio, command/query por bus, mapeo de errores en un único sitio, migración para cada cambio de esquema, tests de la capa que tocas, `pnpm verify` en verde.

| Pieza | Solo si… |
|---|---|
| Evento de dominio + outbox | algo reacciona o lo consumirá otro sistema. **No crear eventos especulativos.** |
| Dataloader | un campo anidado del esquema consulta BD |
| Value object propio | hay regla de validación o el tipo se confunde con otro (IDs). Un `string` libre sin reglas no lo necesita |
| Índice en migración | añades un filtro/orden/FK nuevo en una query (`WHERE author_id = …` ⇒ `CREATE INDEX`) |
| Subscriber | hay evento que reaccionar; debe ser **idempotente** |
| Tool MCP | el caso de uso debe poder usarlo un agente de IA. No todo caso de uso es una tool (los destructivos o administrativos, solo si se decide expresamente) |
| Política de autorización | **Siempre.** Todo command/query handler nuevo empieza con `requirePrincipal(ctx)` y su política (§7). Sin excepciones, tampoco para lecturas |

**Proyecto nuevo sin eventos:** borra `kit/event.ts`, `kit/transaction.ts`, `platform/storage/postgres/{outbox,tx}.ts`, el relay del bootstrap, la tabla `outbox`, `domain/events.ts` e `increasing/`, y vuelve a copiarlos del esqueleto el día que haya el primer evento. **Migraciones:** mientras nada se haya aplicado en ningún entorno puedes reemplazar `000001_init`; en cuanto exista un entorno con ella aplicada, solo migraciones nuevas.

## 3. Dominio (`src/domain/`)

- Solo `kit` y la librería estándar de Node (`node:`). Nada de zod, pg, jose, OpenTelemetry (la puerta lo impide).
- **Value object = string «branded»** (`CourseId`) con una función que valida (`courseId(value)`): un valor construido es siempre válido y no se confunde con otro id. **Agregado:** campos `readonly`, constructor privado, `static create(primitivos…, meta)` que construye los VO y registra el evento; `pullEvents()` devuelve **y vacía** (`splice(0)`).
- Errores: clases. Los de validación extienden `InvalidArgumentError`; `NotFoundError` y `AlreadyExistsError` son las otras categorías. Se mapean con un `instanceof` en `errcode`.
- **Tiempo e ids no deterministas se inyectan** (`Clock`, `IdGenerator` de `kit`): el agregado recibe `{ eventId, occurredOn }`; nunca `new Date()` ni `randomUUID()` dentro de una regla.
- Puerto de **escritura** (`CourseRepository`) junto al agregado, con `ctx: Context` primero. Puertos de **lectura** (`CourseReader`) en la carpeta de la query.
- Sintaxis **borrable** (el runtime es Node con *type stripping*): nada de `enum`, `namespace` ni propiedades en parámetros de constructor; usa `#privado`, `as const` y `import type`.

## 4. Aplicación (`src/<gerundio>/`)

- Solo `domain` y `kit`. No se importan entre sí. Servicio con puertos por constructor; **tipos primitivos** de entrada.
- **Command:** objeto con `type`; el handler hace `as` al tipo concreto y delega; devuelve **solo `void`** (lanza para fallar). Los IDs los genera el cliente (UUID).
- **Query:** `Query<R>` tipa su respuesta; el handler **valida** ids y parámetros (`courseId(q.id)`) antes de tocar el reader y devuelve un **read model** propio, nunca el agregado. Sin efectos. Paginación keyset, `first` con tope (`MAX_PAGE_SIZE`).
- **Consistencia evento+dato:** el servicio hace `transactor.do(ctx, async (tx) => { repo.save(tx, x); publisher.publish(tx, x.pullEvents()) })` donde el `publisher` es el **outbox** transaccional; un relay publica al bus (`FOR UPDATE SKIP LOCKED`, at-least-once). Nunca `save` seguido de `publish` a un bus fuera de transacción.
- Bus: command/query sin handler ⇒ **error** (no devolver `undefined`).
- **Autorización:** primera sentencia de cada `handle`: `requirePrincipal(ctx)` y después la política (roles y, si aplica, propiedad: `principal.subject` frente al id del command). Lanza `UnauthenticatedError` / `ForbiddenError`. Se decide **antes** de validar el input o tocar puertos; un test por política demuestra que el denegado no llega al repositorio. **Excepción única:** si la propiedad solo se conoce leyendo el recurso, el handler comprueba autenticación y rol antes de cualquier puerto y el servicio de aplicación carga el recurso y comprueba la propiedad **antes de cualquier escritura** (el test demuestra que el denegado no llega a `save`/`publish`). Sigue siendo la capa de aplicación quien decide.

## 5. Infraestructura

**GraphQL** (`platform/graphql`): ver `src/platform/graphql/` del esqueleto.
- Schema-first, un `.graphql` por recurso. `pnpm generate` (graphql-codegen) y commit del generado; `pnpm verify` falla si deja diff. Nunca editar `generated/`.
- Los tipos GraphQL se mapean a read models (mappers de codegen), nunca a agregados ni filas SQL.
- Resolver fino: input → Command/Query → bus → mapear. Mutation devuelve payload mínimo (`{ id }`); nada de lógica ni BD.
- Campo anidado con BD ⇒ dataloader **por request** que llama una **query por lotes** (`WHERE id = ANY($1::uuid[])`). El test debe probar **1 llamada** para N filas.
- Listas siempre paginadas (`nodes` + `pageInfo{endCursor,hasNextPage}`).
- Límites: complejidad fija y profundidad máxima (reglas de validación propias), timeout por request, cuerpo ≤ 1 MiB, introspección y playground **solo** si `APP_ENV=local`.
- Errores: un único presenter; `HTTP 200` + `errors[].extensions.code` ∈ `BAD_USER_INPUT | NOT_FOUND | CONFLICT | UNAUTHENTICATED | FORBIDDEN | INTERNAL`. Lo desconocido se **loguea y se oculta** (`"internal error"`).
- Esquema: `camelCase` campos, `PascalCase` tipos, mutations verbo+recurso, `XxxInput`/`XxxPayload`, no-nulo por defecto, deprecar con `@deprecated` (no hay `/v1`).

**Hono** (`platform/server`): rutas `POST /graphql`, `GET /health` (pública), `GET /playground` (local) y `/mcp` solo si se monta. Nada más. Middleware propio: `recovery`, `logging` (pino, sin cabeceras ni cuerpos), `authn`. Cierre ordenado con `close()`.

**MCP** (`platform/mcpserver`, SDK oficial): adaptador primario como GraphQL.
- **Activable:** `APP_MCPENABLED` (false por defecto). Apagado, `/mcp` no existe (404). Los tests de config fijan el valor por defecto.
- Transporte *streamable HTTP* **sin estado** (`sessionIdGenerator: undefined`, `enableJsonResponse`): una petición = un POST, sin afinidad de sesión.
- Cada tool = un command/query por el bus (instrumentado). Entrada con esquema `zod` (solo forma). **Nada de lógica, ni de autorización, ni de acceso a storage**: la política sigue en el handler, y `/mcp` pasa por el mismo middleware JWT que `/graphql` (token inválido ⇒ 401; sin token ⇒ la tool devuelve `UNAUTHENTICATED`).
- Errores: un fallo de tool es un **resultado** con `isError: true` y texto `CODIGO: mensaje` con los mismos códigos que GraphQL (`codeOf`); `INTERNAL` se loguea y se devuelve `INTERNAL: internal error`. Nunca lanzar un error de protocolo por un fallo de negocio.
- Tool nueva: registrarla en `createMcpHandler`, con anotaciones (`readOnlyHint` en lecturas), descripción clara para el modelo, su test (§6) y su requisito en `openspec/specs/mcp`.

**Autenticación** (`platform/auth/jwt.ts` + middleware `authn`): el middleware **solo autentica**. Sin cabecera ⇒ pasa como anónimo (el handler responde `UNAUTHENTICATED`); token inválido o caducado ⇒ `401` inmediato con `WWW-Authenticate`; token válido ⇒ `Principal{subject, roles}` en el `Context`. Verificación: solo `HS256`, `exp` y `sub` obligatorios, `iss` y `aud` comprobados, secreto ≥ 32 bytes. Los claims y la librería JWT no salen de `platform/` (la puerta lo impide en aplicación). **Convención:** roles `admin` y `author`; el `sub` de un autor es su author id.

**PostgreSQL** (`platform/storage/postgres`): un `Pool` creado en el bootstrap; SQL a mano con `$1…` (jamás datos concatenados ni plantillas); timeout en cada consulta; el `Transactor` guarda el cliente en un `AsyncLocalStorage` y los repositorios usan el de la transacción si existe; tipo de fila separado del agregado; traducir `23505`→`XAlreadyExistsError`, `23503`→`YNotFoundError` (comprobando el nombre de constraint). Sin ORM. Esquema solo por migración (`sql/migrations`, un runner con `pg_advisory_lock`), nunca editar una aplicada; `uuid`, `timestamptz`, `NOT NULL`, `CHECK`, FKs.

**Config** (`bootstrap/config.ts`): un único objeto validado con `zod`, variables `APP_*`; **el entorno por defecto es `production`**: la comodidad local (secreto de desarrollo, playground, introspección, base de datos local) exige `APP_ENV=local`. Secretos solo por env. Logs JSON con `pino` (con `trace_id`/`span_id`). `APP_MCPENABLED`, `APP_OTELENABLED` (false). `APP_JWTSECRET` ≥ 32 bytes y `APP_DBURL` **obligatorios fuera de local** (el arranque falla). Cierre: parar el servidor, abortar el relay y esperarlo, `telemetry.shutdown()` **antes** de `pool.end()`.

## 6. Tests (por capa)

| Capa | Cómo |
|---|---|
| Dominio | tabla pura; comprobar la clase del error (`InvalidArgumentError`) |
| Servicios/Commands | dobles de los puertos con `vi.fn<Puerto['método']>()`: qué se guarda, qué se publica, y que **un error no publica** |
| Autorización (handlers) | tabla por política: anónimo, sin rol, rol insuficiente, propietario/no propietario, admin; los denegados con dobles **sin llamadas** (no llegan a repo/outbox/tx) |
| JWT | token válido, caducado, sin `exp`, secreto/issuer/audience erróneos, sin `sub`, `alg: none`, otro HMAC, payload manipulado |
| Query handlers | `Reader` doblado; validación **antes** de leer; paginación (`first + 1`) |
| Resolvers | `app.request` / `yoga.fetch` + buses falsos; mutation despacha el command exacto; mapeo de códigos; **error interno no filtra detalle**; dataloader = 1 llamada; límites de complejidad y profundidad; introspección apagada |
| Repos/readers/outbox | `@testcontainers/postgresql` con Postgres real + migraciones; rollback conjunto dato+evento; relay entrega y no repite; dos relays no entregan lo mismo |
| Server | `app.request`: rutas existentes, **ausencia** de REST de negocio, tokens malos ⇒ 401, y un flujo token → `Principal` en el `Context` del command bus |
| MCP | cliente MCP real del SDK contra el handler en proceso: lista de tools; el `Principal` llega al bus; cada código de error e `INTERNAL` oculto; entrada mal formada no llega al bus; con el servidor: apagado ⇒ 404, token inválido ⇒ 401 |
| Config | valores por defecto de los interruptores apagados y activables por env; secreto y BD obligatorios fuera de local; el error no imprime el secreto |
| Telemetría | `newTelemetryRecorder()` (SDK en memoria): span y métrica por command/query con `app.outcome`; error de negocio ⇒ span sin fallo, `INTERNAL` ⇒ fallo; un solo trace HTTP→GraphQL→bus con `traceparent` entrante; **no se filtran** documento, variables ni parámetros SQL; el relay enlaza (link) al trace del productor |
| Puerta de arquitectura | violaciones plantadas por regla (`scripts/gates/check-architecture.test.ts`) |

**Cómo se trabaja:** escribe primero el test que falla por la razón correcta, luego el código mínimo que lo pasa. Un bug se arregla con un test que lo reproduce. Tests deterministas, aislados y seguros en la suite completa (sin esperas por orden). Dobles solo en los puertos; la BD es Postgres real. `SHORT=1 pnpm test` salta Docker. Con Docker no estándar: `DOCKER_HOST=unix://…`.

## 7. Autorización, observabilidad, seguridad

- **Autorización.** Identidad: JWT → `Principal` en el `Context` (§5). **Decisión: siempre en el handler de aplicación** (`creating`: admin para cualquiera, author solo para sí mismo; `registering`: solo admin; `finding`: cualquier autenticado). Nunca en el resolver, en el middleware ni en storage. Cada mutation/query nueva declara su política en el código y en un test; las destructivas (`delete*`) y las que tocan datos de terceros exigen propietario o `admin`. Un secreto compartido HS256 es un `shortcut:`: con IdP externo pasar a RS256/ES256 + JWKS.
- **Observabilidad.** Apagada por defecto. Reglas:
  - **Nada de OpenTelemetry en dominio, aplicación ni `kit`** (la puerta lo impide). Los command/query se instrumentan con **decoradores de los buses**; HTTP con un middleware de Hono; GraphQL con un plugin de yoga; la BD con un span por operación en el adaptador. Un caso de uso nuevo queda instrumentado sin tocar nada.
  - `Telemetry` (tracer, meter, propagador) se **inyecta**; los globals de OTel solo los toca `setupTelemetry` (el gestor de contexto). En tests, `noopTelemetry()` o `newTelemetryRecorder()`.
  - **Semántica de errores:** `codeOf(err)` clasifica una sola vez. Los errores de negocio se anotan en `app.outcome` pero **no marcan el span como fallido**; solo `INTERNAL` lo hace. Así las alertas por tasa de error no se disparan por 404.
  - **Sin datos sensibles ni cardinalidad alta:** jamás documento GraphQL, variables ni parámetros SQL; etiquetas de métrica = tipo de operación, campo raíz, resultado; el nombre de operación que elige el cliente va solo en el span.
  - **Métricas:** `app.command.duration`, `app.query.duration`, `graphql.server.operation.duration`, `outbox.events.{published,failed}`, `outbox.pending`, `outbox.oldest.age`, pool de pg. Una métrica nueva se declara en `platform/` y se documenta en `openspec/specs/telemetry`.
  - **Logs:** `pino` con `trace_id`/`span_id` si hay span.
  - **Asíncrono:** el outbox guarda el `traceparent` del productor (`trace_context jsonb`); el relay abre un span **nuevo enlazado (link)**, no hijo. El polling no genera trazas.
  - `/health` no se traza. Al apagar: `shutdown` de telemetría **antes** de cerrar el pool (los gauges consultan la BD).
  - Local: `docker compose --profile observability up -d` y `APP_OTELENABLED=true OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318`.
- `/health` solo liveness; si se necesita readiness, `/readyz` que haga `SELECT 1`.

## 8. Checklist de un cambio (spec primero con OpenSpec)

**OpenSpec** guarda el contrato de comportamiento (`openspec/specs/<capacidad>/spec.md`: requisitos `SHALL/MUST` con escenarios `WHEN/THEN`: operaciones GraphQL, códigos de error, políticas de autorización, señales de telemetría). **No** describe clases ni carpetas (eso lo hace cumplir la puerta). Flujo para todo cambio de comportamiento:

1. `/openspec-propose "<idea>"` (o crear `openspec/changes/<nombre>/{proposal.md,design.md,tasks.md,specs/<capacidad>/spec.md}` a mano). Los specs del cambio son **deltas**: `## ADDED|MODIFIED|REMOVED Requirements`.
2. `pnpm specs` (= `openspec validate --all --strict`) en verde **antes** de escribir código.
3. Implementar siguiendo `tasks.md` (test primero), `/openspec-apply-change`.
4. `/openspec-archive-change` fusiona los deltas en `openspec/specs/`. CI ejecuta `pnpm specs`.

Toda mutation/query nueva añade un delta a `graphql-api` (la operación y sus códigos de error), además de `authorization` si hay política nueva. Telemetría: un command/query nuevo **ya queda cubierto** por las señales genéricas; ante «quiero ver cuántos X» no se añade instrumento ni import de OTel: se documenta en `telemetry` qué señal lo responde y se prueba con el recorder. Un cambio solo de refactor no necesita cambio OpenSpec. Si el comportamiento ya existe y no tiene spec, escribirla es parte del cambio.

Código:

1. Dominio: VO/agregado/error (+test) · 2. Migración (+índice si hay filtro nuevo) · 3. Escritura: puerto → servicio → command + handler **con `requirePrincipal` y política** (+test de la política) · 3'. Lectura: query + handler **con `requirePrincipal`** + read model + `Reader` (+test) · 4. Adaptador postgres (+test con Postgres real) · 5. `.graphql` → `pnpm generate` → resolver (+dataloader si anidado) (+test) · 6. Registrar handlers en el bootstrap (los buses ya llegan instrumentados); si un agente debe usarlo, una tool en `mcpserver` · 7. Probar a mano con `pnpm token --sub … --roles …` si cambia la política · 8. Un error de dominio nuevo se añade **solo** en `errcode` · 9. `pnpm verify` en verde y `pnpm generate` sin diff.

## 9. Errores frecuentes

| Error | Corrección |
|---|---|
| Resolver llama a repositorio/servicio o tiene reglas | Resolver → bus → handler → dominio |
| Port de repositorio en `platform/` | Al dominio (escritura) / a la carpeta de la query (lectura) |
| Command que devuelve datos; query que muta | Command solo `void`; query solo read model |
| Query devuelve agregado | Read model propio |
| `save` y luego `publish` a un bus, sin transacción/outbox | `transactor.do` + outbox |
| Subscriber no idempotente | At-least-once: dedup por id de evento o de agregado |
| N+1 en campo anidado | Dataloader + query por lotes |
| Filtro nuevo sin índice | Migración con `CREATE INDEX` |
| Endpoint REST nuevo | Schema GraphQL; solo `/health` es REST (y `/mcp` si está activo) |
| Tool MCP que llama a repositorio/storage, decide permisos o duplica reglas | Tool → bus → handler; la política vive en el handler |
| `/mcp` siempre montado o activo por defecto | Opt-in con `APP_MCPENABLED`; apagado ⇒ 404 |
| Lanzar el error por el protocolo MCP en un fallo de negocio | Resultado `isError` con `CODIGO: mensaje` (`codeOf`) |
| Sesiones de servidor en MCP | Sin estado + respuestas JSON |
| Código sin test o con el test escrito después y que no puede fallar | Test primero; el test debe fallar sin el cambio |
| Handler sin `requirePrincipal`, o política en el resolver/middleware | Política siempre en el handler de aplicación |
| Importar `jose` o leer claims fuera de `platform/auth` | Usar `Principal` de `kit` |
| Secreto JWT con valor por defecto fuera de local, o < 32 bytes | Obligatorio por env; el arranque falla |
| `jwt.verify` sin `algorithms`, token sin `exp`, sin `iss`/`aud` | Solo HS256 + `exp` + `sub` + `iss` + `aud` |
| `APP_ENV` que por defecto es local | El defecto es `production` |
| Introspección/playground fuera de local | `APP_ENV=local` |
| Devolver el error crudo de BD (`err.message`) | Presenter con `INTERNAL` genérico + log |
| SQL con datos concatenados o plantillas | `$1…` con parámetros |
| Adaptador provisional (`log`, fake) que devuelve éxito, con valor por defecto fuera de local | Un adaptador que no hace el efecto real **no puede ser el valor por defecto ni arrancar fuera de `APP_ENV=local`**: el arranque falla; si el efecto aún no puede ocurrir, lanzar (el evento queda pendiente) en vez de marcarlo como entregado |
| Importar `@opentelemetry/*` en dominio/aplicación/`kit`, o abrir spans a mano en un handler | Decoradores de bus en `platform/telemetry` |
| Marcar el span como error por un `NOT_FOUND`/`FORBIDDEN` | Solo `INTERNAL` falla el span; el resto va en `app.outcome` |
| Etiqueta de métrica con id, nombre de operación del cliente o texto de la query | Etiquetas de baja cardinalidad; el detalle, solo en el span |
| Registrar documento/variables GraphQL o parámetros SQL | Nunca; contienen datos personales |
| Clasificar errores otra vez en el presenter y en la telemetría | `codeOf` único |
| `new Date()`/`randomUUID()` dentro de una regla de negocio | `Clock`/`IdGenerator` inyectados |
| `enum`, `namespace`, propiedades en parámetros del constructor | Sintaxis borrable: `as const`, `#campos` |
| Cambiar comportamiento sin spec o con `pnpm specs` en rojo | Propuesta/delta OpenSpec primero |
| Spec que describe clases, carpetas o librerías | Solo comportamiento observable |
| Interfaces `IFoo`, constantes en minúscula, `util/` | `Foo`, `MAX_SIZE`, `name` |
| Editar `generated/` a mano | `pnpm generate` |

## 10. Gotchas verificados construyendo el esqueleto

Ver la sección «Gotchas» del `README.md` de `api/ts` (versiones de Node y de OpenTelemetry que casan, sintaxis borrable, `pnpm-workspace.yaml` generado, `DOCKER_HOST`, puerta que solo ve imports estáticos, otras trampas halladas).

## Fuentes

CodelyTV/go-hexagonal_http_api-course (layout, buses, VOs, eventos) · `go-hexagonal-api` (este mismo repo: el gemelo en Go del que se portan reglas y semántica). Query bus, GraphQL, outbox y puerta de arquitectura son extensión propia, verificada en el esqueleto.
