---
name: go-worker
description: "Use when creating, extending or reviewing a Go background worker or scraper: a process that claims jobs from a backend, holds a lease on each, runs sources/providers with retries, quotas and cancellation, and reports results (new worker project, new source, scheduler, lease heartbeat, retry policy, quota, events, backend client, config, Dockerfile, tests, depguard layering)."
---

# Worker de jobs en Go

**El backend es dueño del estado; el worker solo toma un lease sobre cada job. Ante la duda, no reportes nada y deja que el lease expire: el backend lo reencola. Un worker que adivina el estado de un job lo corrompe.**

La referencia verificada es el esqueleto `worker/go` de `Tutitoos/open-lintel`. Para empezar un proyecto, no lo reescribas desde cero:

```sh
git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel
cp -R /tmp/open-lintel/worker/go <nombre> && cd <nombre> && rm -rf skills testdata && git init
go mod edit -module <tu/módulo>   # y sustituye el import path en los .go y en .golangci.yml
```

Para añadir una fuente, copia `internal/sources/example` (nunca la tomes del repo de otro producto). Es un esqueleto de **patrones**: nada de aquí es de un producto concreto.

## Obligatorio / condicional

| Pieza | Regla |
|---|---|
| Pool fijo + cola acotada, `context` en todo, apagado por señal | obligatorio |
| Lease con heartbeat, cancelación por polling, escritura terminal con contexto propio | obligatorio |
| Reintentos solo de errores que se declaran reintentables, con tope | obligatorio |
| Config que falla cerrada, secretos fuera del código y de la imagen | obligatorio |
| `depguard` con las capas de §1, `go test -race`, tests del ciclo de vida (§8) | obligatorio |
| Cuota por ventana (§3) | condicional: si hay jobs automáticos contra un proveedor limitado |
| Puerta de concurrencia por fuente (§3) | condicional: si el proveedor limita o banea |
| Eventos de progreso al backend (§5) | condicional: si el backend los muestra a operadores |
| Navegador headless | condicional: solo si la fuente no se puede leer por HTTP; va detrás de la misma interfaz `Source` |

## 1. Estructura y capas

```
cmd/workerd/            raíz de composición: el único sitio que importa todo
internal/domain/        Job, Result, Event, Source (puerto), errores, tipos del contrato con el backend
internal/queue/         cola acotada con prioridad
internal/retry/         política de reintentos
internal/events/        sink con secuencia y redacción
internal/scheduler/     núcleo: claim, lease, ejecución, reporte
internal/backend/       adaptador HTTP del sistema de registro
internal/sources/<x>/   una fuente por paquete, con testdata/
internal/config/        entorno → struct validada
```

| Paquete | Puede importar |
|---|---|
| `domain` | solo la librería estándar |
| `queue`, `retry`, `events` | `domain` |
| `scheduler` | `domain`, `queue`, `retry`, `events`. **Nunca** `backend` ni una fuente concreta |
| `backend`, `sources/*` | `domain`. **Nunca** `scheduler`, ni entre sí |
| `config` | estándar + `envconfig` |

`.golangci.yml` lo impone con `depguard` (más `bodyclose` y `noctx`). El puerto `Backend` lo **declara el scheduler** (el consumidor); `internal/backend` lo implementa por HTTP y los tests lo implementan en memoria. Nombres prohibidos: `utils`, `common`, `helpers`, `models`, `services`. Sin variables globales mutables: todo entra por el constructor.

## 2. Concurrencia y ciclo de vida

- **Pool fijo** de `Workers` goroutines que sacan de una cola acotada (`Enqueue` espera hueco, nunca descarta: el lease ya es tuyo). Nada de `go handle(job)` por cada job.
- **`context.Context` en todo**: claim, fuentes, backend. Cada job tiene su `JobTimeout`.
- **Toda goroutine tiene dueño y salida**: `process` espera (`guards.Wait()`) a los observadores de lease y cancelación antes de reportar; ninguna sobrevive a su job.
- **Apagado**: `signal.NotifyContext(SIGINT, SIGTERM)`; al cancelar, `Run` cierra la cola y espera. Los jobs en vuelo se **abandonan, no se fallan**: su lease expira y el backend los reencola.
- **Escrituras terminales (`Fail`, `Cancel`) con un contexto nuevo** (`AckTimeout`): el contexto del job suele estar ya muerto por la causa que vas a reportar.
- **Pánicos**: `recover` solo alrededor de `source.Run`; se convierte en `source_panic` no reintentable. Se registra el tipo y el stack, **nunca el valor** (puede contener lo que la fuente tenía en las manos) y nunca se manda al backend. Un `FindStringSubmatch(...)[1]` sin comprobar tira el proceso entero con todos los jobs en vuelo.
- Estado compartido: detrás de un `sync.Mutex` o no compartido. Un mapa «ya visto» sin candado es un `concurrent map writes` fatal.

## 3. Leases, reintentos y cuota

**Lease.** Claim → heartbeat **inmediato** y luego cada `LeaseRenewInterval` (bastante menos que el TTL del backend). Un job que espera en la cola **también** renueva (`renewQueued` en el bucle de poll): sin eso, un job claimado que espera más que el TTL lo ejecutan dos workers. `ErrLeaseLost` ⇒ cancela el job y **no reportes nada**. Nunca hagas `ack` permanente antes del trabajo: un reinicio perdería el job para siempre.

**Orden de cierre.** `SendResult` → `Complete` → evento `completed`. Fallo ⇒ `Fail(code, message, retryable)` con un `code` estable. Si `Complete` no se puede confirmar, **abandona** (el resultado ya está guardado; contradecirlo con `Fail` sería peor). Un rechazo 4xx del resultado es un fallo real (`result_rejected`); backend caído o red, no dice nada del job: abandona. Las escrituras idempotentes al backend se reintentan mientras el error diga que es reintentable.

**Cancelación.** Polling de `Status` cada `CancelPollInterval`; si pide cancelar, cancela el contexto del job y confirma con `Cancel` (no es un fallo). `ErrConflict` al escribir significa que el run ya no admite escrituras: confírmalo como cancelación.

**Reintentos.** `retry.Do` reintenta **solo** errores que implementan `IsRetryable() == true`; un error desconocido no se reintenta (reintentar lo desconocido multiplica la carga). Backoff exponencial con tope y `MaxAttempts` finito. Permanentes (`not_found`, `invalid_input`, fuente desconocida) fallan al primer intento. Nunca `for { ...; time.Sleep(1s) }`: un job envenenado retendría una goroutine para siempre.

**Cuota.** Ventana deslizante: se **reserva** un hueco antes del claim y se **devuelve** si no llegó nada o el job no cuenta (los manuales no consumen). **Puerta por fuente** (`SourceConcurrency`): como mucho N jobs a la vez contra el mismo proveedor.

## 4. Fuentes

- Interfaz `domain.Source{Name; Run(ctx, Job) (Result, error)}`. **Una fuente = un paquete**; añadir una es registrar, no editar el scheduler. Registra solo lo que está activado **y** construido (un `*T` nil dentro de la interfaz no es `nil`).
- **La URL base viene de la config, nunca del job.** El job aporta un identificador validado con una expresión cerrada (`^[A-Za-z0-9-]{1,32}$`). Si el contrato obliga a recibir una URL, valida el host contra una lista permitida por fuente y rechaza el resto (SSRF).
- `http.Client` propio con `Timeout`, sin seguir redirecciones, inyectado por una interfaz `Doer`; nunca `http.DefaultClient`. Cuerpo acotado con `io.LimitReader`.
- **El parser es una función pura** (`bytes → datos`) probada contra un fichero guardado en `testdata/`. Comprueba que la respuesta **trata del elemento pedido** y que los campos obligatorios existen; nunca guardes «el primer match».
- Resultados con códigos estables: `not_found`, `blocked`, `unavailable`, `parse_error`, `invalid_input`, `unexpected_status`. Los mensajes **no llevan URLs ni cuerpos** del proveedor.
- Las pruebas contra el proveedor real son opt-in (`EXAMPLE_LIVE_CHECK=1`) y nunca corren en CI.

## 5. Cliente del backend

Token **solo** en `Authorization: Bearer`, nunca en la URL. `http.Client` con `Timeout` y `CheckRedirect: ErrUseLastResponse`. Los errores son `*domain.BackendError` con operación y estado, **sin URL, cuerpo ni cabeceras**. 404/409 de heartbeat y status ⇒ `ErrLeaseLost`; 409 de escrituras ⇒ `ErrConflict`; 429 y 5xx son reintentables, el resto de 4xx no. Cuerpo de respuesta acotado y jobs reclamados validados (id y fuente). Eventos: secuencia por run, mensaje y metadatos acotados y **redactados** (Bearer, `token=`, claves sensibles); el envío es best effort y nunca falla un job.

## 6. Config y operación

- `envconfig`; **falla cerrada**: token obligatorio y ≥16 caracteres, `https` salvo `BACKEND_ALLOW_INSECURE=true` explícito, duraciones y contadores > 0. Ningún error imprime el token. Sin valores por defecto para secretos.
- Logs con `slog` JSON y `runId`/`phase`; nada de `fmt.Println`/`log.Printf`.
- Dockerfile multi-stage con **versión fijada** de Go, imagen final `distroless/static:nonroot`, ningún secreto en `ENV` ni `ARG`. `.env.example` sin comentarios en la misma línea (muchos cargadores los meten en el valor).
- No hay endpoint de salud en el esqueleto: `shortcut: sin liveness, añade un fichero latido o /healthz cuando el orquestador lo necesite`.

## 7. Seguridad (lista corta)

Secretos fuera del código, de la imagen y de las URLs; verificación TLS siempre activa (`InsecureSkipVerify` jamás); URL de proveedor jamás del job sin lista de hosts; cuerpos acotados; mensajes de error sin cuerpos ni URLs; logs sin token; token rotado cuando haya estado en el historial de git.

## 8. Tests y puertas

| Qué | Test mínimo |
|---|---|
| Scheduler | completa y reporta una vez; reintenta lo reintentable y falla lo demás una vez; pánico ⇒ `source_panic` y el worker sigue; cancelación ⇒ `Cancel` y no `Fail`, en contexto nuevo; lease perdido ⇒ nada reportado; timeout ⇒ `timeout` reintentable; apagado ⇒ nada reportado; heartbeats durante un job largo y ninguno tras `process`; cola con heartbeat; puerta por fuente |
| Cuota | respeta el límite; un claim vacío devuelve el hueco; el manual no consume |
| Backend (`httptest`) | token solo en cabecera; mapeo de estados; reintentable/no; el error no contiene URL ni token; no sigue redirecciones |
| Fuente | fixture guardado; cada resultado mapea a su código; entrada inválida no toca la red; cancelación no es un fallo |
| Config | cada configuración insegura se rechaza sin imprimir el token |
| E2E | cliente HTTP real + scheduler + fuente contra dos servidores `httptest` |

Puertas: `go vet ./...`, `golangci-lint run ./...` (depguard), `go test -race ./...`. Comprueba que `depguard` dispara **plantando** un import prohibido y que un test protege un invariante **rompiéndolo** a propósito y viendo rojo.

## 9. Errores frecuentes

| Error | Corrección |
|---|---|
| `go handle(job)` por job | Pool fijo + cola acotada |
| Ack permanente al reclamar | Lease + heartbeat; completar después del resultado |
| `for { retry; Sleep }` | `retry.Do` con tope y errores que se declaran reintentables |
| `http.Get(job.URL)` | URL base de la config; host permitido |
| `Fail` con el contexto del job | Contexto nuevo con `AckTimeout` |
| Reportar `Fail` al caer el backend | Abandonar: el lease decide |
| Token en la query o en un log | Cabecera `Authorization`; redactar |
| `regexp...[1]` sin comprobar | Parser puro que valida; `recover` solo en la frontera de la fuente |
| Registrar una fuente `*T` nil | Registrar solo lo construido |
| Un solo `time.After` por vuelta de un bucle largo | `time.NewTimer` y `Stop` |
