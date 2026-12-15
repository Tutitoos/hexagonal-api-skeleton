---
name: go-hexagonal-api
description: "Use when creating, extending or reviewing a Go backend API (new project, new GraphQL query/mutation/resolver, new use case, repository, domain event, outbox, bootstrap/DI, JWT auth, OpenTelemetry traces/metrics, MCP server/tools for AI agents, OpenSpec specs, tests, folder layout, architecture lint) that must follow hexagonal architecture / ports and adapters / DDD / CQRS in the CodelyTV style with Gin, GraphQL (gqlgen) and PostgreSQL (pgx)."
---

# Go Hexagonal API (estilo CodelyTV)

Convención del equipo para APIs Go: hexagonal + CQRS + GraphQL. Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `api/go` (repo público con un esqueleto por stack). Compila, `make lint test` pasa (incl. Postgres real con testcontainers) y se probó de extremo a extremo. Esta skill vive en ese repo (`api/go/skills/go-hexagonal-api/SKILL.md`): no hay otra copia. Para leer los patrones, clónalo: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/api/go` (o, si ya trabajas dentro de una copia, lee el código directamente).

**Proyecto nuevo:** copia solo `api/go` del repo (`git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/api/go <nombre>`), luego renombrar el módulo y el dominio (receta en `api/go/README.md`, sección «Use as a starting point») y verificar con `go generate ./... && go mod tidy && make lint test-short specs`. Borra lo que no uses (§2).
**Código nuevo en un proyecto existente:** leer primero el patrón equivalente del esqueleto y repetirlo. Si el repo ya tiene su propio patrón para algo, manda el del repo.
**Proyecto existente que no sigue esto (API Go heredada):** `go-hexagonal-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `go-hexagonal-rework` lo adapta por rodajas, sin reescribir. Nunca copies el esqueleto encima de un proyecto vivo. Si `skill://go-hexagonal-audit` o `skill://go-hexagonal-rework` no resuelven (skill instalada hace un momento), léelas por ruta: `~/.omp/agent/skills/go-hexagonal-<audit|rework>/SKILL.md`, o `api/go/skills/go-hexagonal-<audit|rework>/SKILL.md` en el repo `open-lintel`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** Gin · GraphQL con `99designs/gqlgen` (schema-first) · PostgreSQL con `jackc/pgx/v5` (`pgxpool`) · `golang-migrate` · `kelseyhightower/envconfig` · `log/slog` · mockery · testify · testcontainers-go · `modelcontextprotocol/go-sdk` (MCP, opcional).
**Única API = GraphQL.** REST solo `GET /health`. Excepción: un endpoint MCP opcional (`POST /mcp`, apagado por defecto con `APP_MCPENABLED`) que da a los agentes de IA acceso a los **mismos** casos de uso por los mismos buses (§5). **CQRS obligatorio:** mutation = Command, query = Query, cada una con su bus; el resolver nunca llama a servicios ni repositorios.
**Observabilidad:** OpenTelemetry (trazas + métricas, OTLP) ya integrado y apagado por defecto; vive solo en `platform/` (§7). **Especificación:** OpenSpec (`openspec/`), spec primero para todo cambio de comportamiento (§8).
**Tests (práctica obligatoria):** todo cambio se construye **test primero** (rojo → verde → refactor) y no está terminado sin el test de la capa que toca (§6) y `make generate lint test specs` en verde. Una feature sin test, o un test que no puede fallar (solo comprueba cableado, tautologías, que no lanza), no cuenta. Los tests prueban comportamiento observable y los bordes (errores, denegaciones, límites), no la implementación.
**Principio:** las dependencias apuntan al dominio. Lo hace cumplir `depguard` (`.golangci.yml` del esqueleto), no tu memoria: si `make lint` falla por import, la arquitectura está mal, no el linter.

## 1. Estructura

```
cmd/api/main.go                 # signal.NotifyContext + bootstrap.Run(ctx)
cmd/api/bootstrap/bootstrap.go  # ÚNICO sitio con New...(); config env; errgroup(relay, server)
internal/                       # DOMINIO (package mooc): VOs, agregados, errores, eventos, puertos de escritura
  <gerundio>/                   # APLICACIÓN, un paquete por caso de uso: creating/ finding/ deleting/ ...
  platform/                     # INFRAESTRUCTURA
    graphql/  schema/ generated/ model/ resolver/ dataloader/ errors.go handler.go gqlgen.yml
    server/   Gin: /graphql, /health, /mcp (solo si se monta), /playground (solo local), middleware/{recovery,logging,authn} + otelgin
    mcpserver/  adaptador primario MCP: tools → command/query → bus (sin storage, sin reglas)
    auth/jwt/ verificación (y emisión para tests/dev) de JWT HS256
    storage/postgres/  repository, reader, tx, outbox(+relay), telemetry.go (NewPool con otelpgx, gauges del outbox)   storage/storagemocks/
    bus/inmemory/
    errcode/  única clasificación error→código (la usan el presenter GraphQL y la telemetría)
    telemetry/  Setup (OTLP|stdout), slog con trace_id, decoradores de los buses, telemetrytest/ (recorder en memoria)
openspec/{config.yaml,specs/<capacidad>/spec.md,changes/}   # contrato de comportamiento; .agents/skills/openspec-* (flujo del agente)
deploy/otel-collector.yaml      # collector local (docker compose --profile observability)
kit/{command,query,event,transaction,auth}/ (+*mocks)   # contratos sin lógica de negocio (auth = Principal en ctx + ErrUnauthenticated/ErrForbidden)
cmd/devtoken/                   # JWT de desarrollo: make token SUB=… ROLES=…
sql/migrations/NNNNNN_x.{up,down}.sql  (+ migrations.go con embed)
.golangci.yml  Makefile  Dockerfile  docker-compose.yaml  .github/workflows/ci.yaml
```

Prohibido: `models/ controllers/ services/ usecases/ utils/ helpers/ common/`. Escritura y lectura en paquetes distintos (`creating/` vs `finding/`).

## 2. Qué es obligatorio y qué depende

Antes de añadir nada, decide con esta tabla. **Obligatorio siempre**: capas y dependencias, puerto en el dominio, command/query por bus, mapeo de errores en un único sitio, migración para cada cambio de esquema, tests de la capa que tocas, `make generate lint test` en verde.

| Pieza | Solo si… |
|---|---|
| Evento de dominio + outbox | algo reacciona o lo consumirá otro sistema. **No crear eventos especulativos.** |
| Dataloader | un campo anidado del esquema consulta BD |
| Value object propio | hay regla de validación o el tipo se confunde con otro (IDs). Un `string` libre sin reglas no lo necesita |
| Índice en migración | añades un filtro/orden/FK nuevo en una query (`WHERE author_id = …` ⇒ `CREATE INDEX`) |
| Subscriber | hay evento que reaccionar; debe ser **idempotente** |
| Tool MCP | el caso de uso debe poder usarlo un agente de IA. No todo caso de uso es una tool (los destructivos o administrativos, solo si se decide expresamente). |
| Política de autorización | **Siempre.** Todo command/query handler nuevo empieza con `auth.Require(ctx)` y su política (§7). Sin excepciones, tampoco para lecturas. |

**Proyecto nuevo sin eventos:** al copiar el esqueleto, borra lo que no uses (`kit/event`, `kit/transaction`, `storage/postgres/{outbox,tx}.go`, relay y `errgroup` del bootstrap, tabla `outbox`, `eventmocks`, `transactionmocks`, `internal/events.go`, `internal/increasing/`) y vuelve a copiarlo del esqueleto el día que haya el primer evento. **Migraciones:** mientras nada se haya aplicado en ningún entorno puedes reemplazar `000001_init`; en cuanto exista un entorno con ella aplicada, solo migraciones nuevas.

## 3. Dominio (`internal/*.go`)

- Solo stdlib, `uuid` y `kit` (depguard strict). Sin tags `json/db/gql` salvo en eventos (que van a JSON).
- VO: campo privado, `NewX(string) (X, error)`, `String()`. Agregado: campos privados, `NewX(primitivos...)` construye los VO, getters sin `Get`, `Record`/`PullEvents` con **receptor puntero** (con valor nunca limpia: bug del curso de Codely).
- Errores: sentinels. Los de validación cuelgan de `ErrInvalidArgument` (`fmt.Errorf("%w: …", ErrInvalidArgument)`) para mapearlos por categoría con `errors.Is`.
- Puerto de **escritura** (`CourseRepository`) junto al agregado, con `context.Context` primero y `//go:generate mockery`. Puertos de **lectura** (`CourseReader`) en el paquete de la query.

## 4. Aplicación (`internal/<gerundio>/`)

- Solo dominio + `kit`. Servicio con puertos por constructor; **tipos primitivos** de entrada.
- **Command:** `Type()`, handler hace type-assert y delega; devuelve **solo `error`**. IDs los genera el cliente (UUID).
- **Query:** handler **valida** los IDs/parámetros (`NewCourseID`) antes de tocar el reader y devuelve un **read model** propio, nunca el agregado. Sin efectos. Paginación keyset, `first` con tope (`MaxPageSize`).
- **Consistencia evento+dato:** el servicio hace `transactor.Do(ctx, func(ctx){ repo.Save; publisher.Publish })` donde el `Publisher` es el **outbox** transaccional; un relay publica al bus (`FOR UPDATE SKIP LOCKED`, at-least-once). Nunca `Save` seguido de `Publish` a un bus fuera de tx.
- Bus: command/query sin handler ⇒ **error** (el curso devuelve `nil`: no copiarlo).
- **Autorización:** primera sentencia de cada `Handle`: `p, err := auth.Require(ctx)` y después la política (roles y, si aplica, propiedad del recurso: `p.Subject` vs el id del command). Devuelve `auth.ErrUnauthenticated` / `auth.ErrForbidden`. Se decide **antes** de validar el input o tocar puertos; un test por política demuestra que el denegado no llega al repositorio. **Excepción única:** si la propiedad solo se conoce leyendo el recurso (p. ej. renombrar un curso cuyo autor está en BD), el handler comprueba autenticación y rol antes de cualquier puerto, y el servicio de aplicación carga el recurso y comprueba la propiedad **antes de cualquier escritura** (el test demuestra que el denegado no llega a `Save`/`Update`/`Publish`). Sigue siendo la capa de aplicación, nunca resolver ni storage. La política vive en el handler del caso de uso (no en el resolver, no en storage, no en el dominio).
- Tiempo/IDs no deterministas en la lógica ⇒ inyectar `Clock`/generador; no llamar a `time.Now()` en reglas de negocio.

## 5. Infraestructura

**GraphQL** (`platform/graphql`): ver `internal/platform/graphql/` del esqueleto.
- Schema-first, un `.graphqls` por recurso. `go generate ./...` (gqlgen se ejecuta **desde su directorio**); commit del generado; CI falla si deja diff. Nunca editar `generated/`; helpers en `resolver.go` (gqlgen borra funciones sueltas de `*.resolvers.go`).
- Tipos GraphQL ⇒ read models (`models:` en `gqlgen.yml`), nunca agregados ni filas SQL.
- Resolver fino: input → Command/Query → bus → mapear. Mutation devuelve payload mínimo (`{ id }`); nada de lógica ni BD.
- Campo anidado con BD ⇒ dataloader por request (`vikstrous/dataloadgen`) que llama una **query por lotes** (`WHERE id = ANY($1::uuid[])`). El test debe probar **1 llamada** para N filas.
- Listas siempre paginadas (`nodes` + `pageInfo{endCursor,hasNextPage}`).
- Límites: `FixedComplexityLimit` (gqlgen **no** trae límite de profundidad; la complejidad lo cubre), timeout por request, body ≤ 1 MiB, introspección y playground **solo** si `APP_ENV=local`.
- Errores: un único `ErrorPresenter`; `HTTP 200` + `errors[].extensions.code` ∈ `BAD_USER_INPUT | NOT_FOUND | CONFLICT | UNAUTHENTICATED | FORBIDDEN | INTERNAL`. Lo desconocido se **loguea y se oculta** (`"internal error"`).
- Esquema: `camelCase` campos, `PascalCase` tipos, mutations verbo+recurso, `XxxInput`/`XxxPayload`, no-nulo por defecto, deprecar con `@deprecated` (no hay `/v1`).

**Gin** (`platform/server`): `gin.New()`, nunca `Default()`; `recovery` + `logging` (slog) + `authn` propios; `ReadHeaderTimeout`; graceful shutdown; direcciones con `net.JoinHostPort`. Rutas: `POST /graphql`, `GET /health` (pública), `GET /playground` (local) y `/mcp` solo si `APP_MCPENABLED`. Nada más.

**MCP** (`platform/mcpserver`, SDK oficial `modelcontextprotocol/go-sdk`): adaptador primario como GraphQL.
- **Activable:** `APP_MCPENABLED` (false por defecto). Apagado, `/mcp` no existe (404). Se monta con `server.MountMCP` solo si está activo; los tests de config fijan el valor por defecto.
- Transporte *streamable HTTP* **sin estado** (`Stateless`, `JSONResponse`): una petición = un POST, sin afinidad de sesión.
- Cada tool = un command/query por el bus (instrumentado). Entrada con struct + `jsonschema` (el SDK valida el esquema). **Nada de lógica, ni de autorización, ni de acceso a storage**: la política sigue en el handler de aplicación, y `/mcp` pasa por el mismo middleware JWT que `/graphql` (token inválido ⇒ 401; sin token ⇒ la tool devuelve `UNAUTHENTICATED`).
- Errores: un fallo de tool es un **resultado** con `isError: true` y texto `CODIGO: mensaje` con los mismos códigos que GraphQL (`errcode.Of`); `INTERNAL` se loguea y se devuelve `INTERNAL: internal error`. Nunca devolver el `error` de Go por el protocolo para un fallo de negocio.
- Telemetría: sin instrumentos propios; ya sale el span HTTP y los de los buses.
- Tool nueva: una llamada `mcp.AddTool`, anotaciones (`ReadOnlyHint` en lecturas), descripción clara para el modelo, y su test (§6) y su requisito en `openspec/specs/mcp`.

**Autenticación** (`platform/auth/jwt` + `middleware/authn`): el middleware **solo autentica**. Sin cabecera ⇒ pasa como anónimo (el handler responde `UNAUTHENTICATED`); token inválido o caducado ⇒ `401` inmediato con `WWW-Authenticate`; token válido ⇒ `kit/auth.Principal{Subject, Roles}` en el `ctx`. Verificación: solo `HS256`, `exp` obligatorio, `iss` y `aud` comprobados, `sub` obligatorio, secreto ≥ 32 bytes. Los claims y la librería JWT no salen de `platform/` (depguard lo impide en aplicación). **Convención:** roles `admin` y `author`; el `sub` de un autor es su author id.

**PostgreSQL** (`platform/storage/postgres`): un `*pgxpool.Pool` creado en bootstrap; SQL a mano con `$1…` (jamás `Sprintf` con datos); `context.WithTimeout(ctx, dbTimeout)` en cada llamada; `exec(ctx,pool)` usa la tx del `ctx` si existe; struct de fila separada del agregado; traducir `pgx.ErrNoRows`→`ErrXNotFound`, `23505`→`ErrXAlreadyExists`, `23503`→`ErrYNotFound` (comprobando el nombre de constraint). Sin `database/sql`, gorm, sqlx. Esquema solo por migración (`golang-migrate`, embed), nunca editar una aplicada; `uuid`, `timestamptz`, `NOT NULL`, `CHECK`, FKs.

**Config** (`bootstrap`): un struct `Config` con `envconfig` (prefijo `APP`), `default:` solo para local; secretos solo por env. Logs JSON con `slog` (envuelto por `telemetry.NewSlogHandler`). MCP: `APP_MCPENABLED` (false). Telemetría: `APP_OTELENABLED` (false), `APP_OTELEXPORTER` (`otlp`|`stdout`), `APP_OTELSAMPLERATIO`, `APP_SERVICENAME`, `APP_SERVICEVERSION`; destino por las variables estándar `OTEL_EXPORTER_OTLP_*`. Cerrar recursos y esperar al relay/servidor con `errgroup`. `APP_JWTSECRET` es **obligatorio fuera de `APP_ENV=local`** (el arranque falla si falta o mide < 32 bytes); en local hay un secreto de desarrollo inseguro.

## 6. Tests (por capa)

| Capa | Cómo |
|---|---|
| Dominio | tabla pura; comprobar `errors.Is(err, ErrInvalidArgument)` |
| Servicios/Commands | mockery (`storagemocks`, `eventmocks`, `transactionmocks`): qué se guarda, qué se publica, y que **un error no publica** |
| Autorización (handlers) | tabla por política: anónimo, sin rol, rol insuficiente, propietario/no propietario, admin; los denegados con mocks **sin expectativas** (no llegan a repo/outbox/tx) |
| JWT | token válido, caducado, sin `exp`, secreto/issuer/audience erróneos, sin `sub`, `alg: none`, otro HMAC, payload manipulado |
| Query handlers | `Reader` mockeado; validación **antes** de leer; paginación (`first+1`) |
| Resolvers | cliente gqlgen (`client.New(NewHandler(...))`) + `commandmocks`/`querymocks`; mutation despacha el command exacto; mapeo de códigos; **error interno no filtra detalle**; dataloader = 1 llamada; límite de complejidad; introspección apagada |
| Repos/readers/outbox | testcontainers con Postgres real + migraciones; rollback conjunto dato+evento; relay entrega y no repite |
| Server | `httptest`: rutas existentes, **ausencia** de REST de negocio, tokens malos ⇒ 401, y un test de flujo token → `Principal` en el `ctx` del command bus |
| MCP | cliente MCP real del SDK contra `httptest` (`StreamableClientTransport`): lista de tools; el `Principal` de la petición llega al bus; cada código de error (`NOT_FOUND`, `FORBIDDEN`…) y `INTERNAL` oculto; entrada mal formada no llega al bus; con el servidor Gin: apagado ⇒ 404, token inválido ⇒ 401, mismo JWT que GraphQL |
| Config | valores por defecto de los interruptores (MCP, telemetría) apagados y activables por env |
| Telemetría | `telemetrytest.New()` (SDK en memoria): span y métrica por command/query/operación con `app.outcome`; error de negocio ⇒ span sin fallo, `INTERNAL` ⇒ fallo; un solo trace Gin→GraphQL→bus con `traceparent` entrante; **no se filtran** documento, variables ni parámetros SQL; el relay enlaza (link) al trace del productor |

**Cómo se trabaja:** escribe primero el test que falla por la razón correcta, luego el código mínimo que lo pasa. Un bug se arregla con un test que lo reproduce. Los tests son deterministas, aislados y seguros en la suite completa (sin sleeps ni orden). Se prefieren dobles solo en los puertos (`*mocks`); la BD es Postgres real.

`go test -race ./...`; `-short` salta Docker. Tabla `tests := []struct{name…}` + `t.Run`. Mocks con `go generate`, nunca a mano. Con Docker no estándar: `DOCKER_HOST=unix://…`.

## 7. Autorización, observabilidad, seguridad

- **Autorización (implementada y verificada en el esqueleto).** Identidad: JWT → `Principal` en `ctx` (§5). **Decisión: siempre en el handler de aplicación** (`creating`: admin para cualquiera, author solo para sí mismo; `registering`: solo admin; `finding`: cualquier autenticado). Nunca en el resolver, en el middleware ni en storage. Cada mutation/query nueva declara su política en el código y en un test; las destructivas (`delete*`) y las que tocan datos de terceros exigen propietario o `admin`. Un secreto compartido HS256 es un `shortcut:`: con IdP externo pasar a RS256/ES256 + JWKS.
- **Observabilidad (implementada y verificada contra un collector OTLP real).** Apagada por defecto. Reglas:
  - **Nada de OpenTelemetry en dominio, aplicación ni `kit`** (depguard lo impide). Los command/query se instrumentan con **decoradores de los buses** (`telemetry.InstrumentCommandBus/QueryBus`); Gin con `otelgin`, pgx con `otelpgx`, GraphQL con una extensión de gqlgen. Un caso de uso nuevo queda instrumentado sin tocar nada.
  - `Telemetry` (providers + propagador) se **inyecta** por constructor; los globals de OTel solo los tocan las librerías de terceros. En tests, `telemetry.Noop()` o `telemetrytest.New()`.
  - **Semántica de errores:** `errcode.Of(err)` clasifica una sola vez. Los errores de negocio (`BAD_USER_INPUT`, `NOT_FOUND`, `CONFLICT`, `UNAUTHENTICATED`, `FORBIDDEN`) se anotan en `app.outcome` pero **no marcan el span como fallido**; solo `INTERNAL` lo hace. Así las alertas por tasa de error no se disparan por 404.
  - **Sin datos sensibles ni cardinalidad alta:** jamás documento GraphQL, variables ni parámetros SQL; etiquetas de métrica = tipo de operación, campo raíz, resultado; el nombre de operación que elige el cliente va solo en el span.
  - **Métricas:** `app.command.duration`, `app.query.duration`, `graphql.server.operation.duration`, `outbox.events.{published,failed}`, `outbox.pending`, `outbox.oldest.age`, HTTP y pool de pgx. Una métrica nueva se declara en `platform/` y se documenta en `openspec/specs/telemetry`.
  - **Logs:** `slog` con `trace_id`/`span_id` si hay span; usar siempre `*Context(ctx, …)`.
  - **Asíncrono:** el outbox guarda el `traceparent` del productor (`trace_context jsonb`); el relay abre un span **nuevo enlazado (link)**, no hijo. El polling no genera trazas (otelpgx solo registra con un span padre).
  - `/health` no se traza. Al apagar: `shutdown` de telemetría **antes** de cerrar el pool (los gauges consultan la BD).
  - Local: `make observe` + `APP_OTELENABLED=true OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317`; el collector de `deploy/` imprime lo recibido (`debug`). En real, cambiar el exporter por el backend del equipo.
- `/health` solo liveness; si se necesita readiness, `/readyz` que haga `pool.Ping`.

## 8. Checklist de un cambio (spec primero con OpenSpec)

**OpenSpec** guarda el contrato de comportamiento (`openspec/specs/<capacidad>/spec.md`: requisitos `SHALL/MUST` con escenarios `WHEN/THEN`: operaciones GraphQL, códigos de error, políticas de autorización, señales de telemetría). **No** describe tipos ni carpetas (eso lo hace cumplir depguard). Flujo para todo cambio de comportamiento:

1. `/openspec-propose "<idea>"` (o crear `openspec/changes/<nombre>/{proposal.md,design.md,tasks.md,specs/<capacidad>/spec.md}` a mano). Los specs del cambio son **deltas**: `## ADDED|MODIFIED|REMOVED Requirements`.
2. `make specs` (= `openspec validate --all --strict`) en verde **antes** de escribir código.
3. Implementar siguiendo `tasks.md` (test primero), `/openspec-apply-change`.
4. `/openspec-archive-change` fusiona los deltas en `openspec/specs/`. CI ejecuta `make specs`.

Toda mutation/query nueva añade un delta a `graphql-api` (la operación, sus códigos de error) además del de `authorization` si hay política nueva. Telemetría: un command/query nuevo **ya queda cubierto** por las señales genéricas (`app.command.duration` por `app.command.type` y `app.outcome`, trazas por bus); ante «quiero ver cuántos X y cuántos fallan» no se añade instrumento ni import de OTel, se documenta en `telemetry` qué señal lo responde y se prueba con `telemetrytest`. Un instrumento nuevo solo si la señal genérica no basta, y entonces vive en `platform/`.

Un cambio solo de refactor (sin comportamiento observable) no necesita cambio OpenSpec. Si el comportamiento ya existe y no tiene spec, escribirla es parte del cambio.

Código:

1. Dominio: VO/agregado/error (+test) · 2. Migración (+índice si hay filtro nuevo) · 3. Escritura: puerto → servicio → command + handler **con `auth.Require` y política** (+test de la política) · 3'. Lectura: query + handler **con `auth.Require`** + read model + `Reader` (+test) · 4. Adaptador postgres (+test testcontainers) · 5. `.graphqls` → `go generate` → resolver (+dataloader si anidado) (+test) · 6. Registrar handlers en bootstrap (los buses ya llegan instrumentados); si un agente debe usarlo, una tool en `mcpserver` · 7. Probar a mano con `make token SUB=… ROLES=…` si cambia la política · 8. Un error de dominio nuevo se añade **solo** en `errcode` · 9. `make generate lint test specs` en verde y `go generate` sin diff.

## 9. Errores frecuentes

| Error | Corrección |
|---|---|
| Resolver llama a repositorio/servicio o tiene reglas | Resolver → bus → handler → dominio |
| Port de repositorio en `platform/` | Al dominio (escritura) / al paquete de la query (lectura) |
| Command que devuelve datos; query que muta | Command solo `error`; query solo read model |
| Query devuelve agregado | Read model propio |
| `Save` y luego `Publish` a bus, sin tx/outbox | `Transactor.Do` + outbox |
| Subscriber no idempotente | At-least-once: dedup por `AggregateID`/`event_id` |
| N+1 en campo anidado | Dataloader + query por lotes |
| Filtro nuevo sin índice | Migración con `CREATE INDEX` |
| Endpoint REST nuevo | Schema GraphQL; solo `/health` es REST (y `/mcp` si está activo) |
| Tool MCP que llama a repositorio/storage, decide permisos o duplica reglas | Tool → bus → handler; la política vive en el handler |
| `/mcp` siempre montado o activo por defecto | Opt-in con `APP_MCPENABLED`; apagado ⇒ 404 |
| Devolver el `error` de Go por el protocolo MCP en un fallo de negocio | Resultado `isError` con `CODIGO: mensaje` (`errcode.Of`) |
| Sesiones de servidor en MCP | Stateless + `JSONResponse` |
| Código sin test o con el test escrito después y que no puede fallar | Test primero; el test debe fallar sin el cambio |
| Handler sin `auth.Require`, o política en el resolver/middleware | Política siempre en el handler de aplicación |
| Importar `golang-jwt` o leer claims fuera de `platform/auth` | Usar `kit/auth.Principal` |
| Secreto JWT con default fuera de local, o < 32 bytes | Obligatorio por env; el arranque falla |
| Aceptar cualquier algoritmo o token sin `exp` | Solo HS256 + `exp` + `iss` + `aud` |
| Introspección/playground fuera de local | `APP_ENV=local` |
| Devolver el error crudo de BD | `ErrorPresenter` con `INTERNAL` genérico + log |
| Adaptador provisional (`log`, fake) que devuelve `nil` y deja registrar el efecto como hecho, con valor por defecto fuera de local | Un adaptador que no hace el efecto real **no puede ser el valor por defecto ni arrancar fuera de `APP_ENV=local`**: el arranque falla; si el efecto aún no puede ocurrir, devolver error (el evento queda pendiente) en vez de marcarlo como entregado |
| Importar `go.opentelemetry.io` en dominio/aplicación/`kit`, o abrir spans a mano en un handler | Decoradores de bus en `platform/telemetry` |
| Marcar el span como error por un `NOT_FOUND`/`FORBIDDEN` | Solo `INTERNAL` falla el span; el resto va en `app.outcome` |
| Etiqueta de métrica con id, nombre de operación del cliente o texto de la query | Etiquetas de baja cardinalidad; el detalle, solo en el span |
| Registrar documento/variables GraphQL o parámetros SQL | Nunca; contienen datos personales |
| Clasificar errores otra vez en el presenter y en la telemetría | `errcode.Of` único |
| Cambiar comportamiento sin spec o con `make specs` en rojo | Propuesta/delta OpenSpec primero |
| Spec que describe structs, paquetes o librerías | Solo comportamiento observable |
| Interfaces `IFoo`, constantes `UPPER_SNAKE`, `Get` en getters, `util/` | Go idiomático: `Foo`, `MaxSize`, `Name()` |
| Editar `generated/` o mocks a mano | Regenerar |
| `fmt.Sprintf("%s:%d")` para direcciones | `net.JoinHostPort` |

## 10. Gotchas verificados construyendo el esqueleto

Ver la lista en el `README.md` del esqueleto, sección «Gotchas» (globs de depguard: `dir/**/*.go` no cubre los ficheros directos de `dir`, hay que añadir `dir/*.go` y **plantar un import prohibido** para comprobar que la regla dispara; SDK de MCP: fallo de tool = resultado, stateless, contexto de la petición llega a la tool, gqlgen y cwd, helpers borrados, `flag.Parse` en `TestMain`, `DOCKER_HOST`, versión de golangci-lint ≥ `go.mod`, depguard mudo si no compila, relay con evento venenoso, modelo de auth y `APP_JWTSECRET`, otelpgx sin span padre, orden de cierre de telemetría y pool, APIs de OTel deprecadas).

## Fuentes

CodelyTV/go-hexagonal_http_api-course (layout, buses, VOs, eventos) · CodelyTV/golang-examples (servicios con interfaz, errores tipados, tests) · RanchoCooper/go-hexagonal (solo: config tipada, `TxManager`, testcontainers, lint). Query bus, GraphQL, outbox y depguard son extensión propia, verificada en el esqueleto. Descartado de Rancho: prefijo `I`, `UPPER_SNAKE`, capas en la raíz, `util/`.
