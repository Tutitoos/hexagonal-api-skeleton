---
name: go-hexagonal-audit
description: "MUST be used for ANY request to audit, review (security, quality, code review), validate or measure an existing Go backend or API, even when the request does not mention hexagonal architecture or this skill (\"audita este backend en Go\", \"audit this Go service\", \"revisa la seguridad\"). Covers layering, CQRS, authorization, JWT, REST vs GraphQL surface, error handling, database access, tests, observability, with reproductions. Read-only; its fixed report format (catalog IDs, N<n> for new findings) is consumed by go-hexagonal-rework, so read this skill before starting the audit, not after."
---

# Auditoría de un proyecto Go contra `go-hexagonal-api`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`go-hexagonal-rework`) lo consume.**

**Tres reglas inamovibles, desde el primer minuto (el resto del documento las desarrolla):**
1. **Numeración:** cada fila lleva un ID del catálogo (§3: `S1`, `C7`, `O5`…) o, si no encaja, `N1`, `N2`… **Nunca** `F-01`, `H1`, `A-1` ni otra serie.
2. **Secciones:** el informe lleva siempre las seis de §5 (Resumen, Hallazgos, Ya cumple, No es hallazgo, Decisiones de producto pendientes, Qué no comprobé) y el cierre «Siguiente paso».
3. **Reproducir y cubrir:** las reproducciones y la cobertura mínima de §3, con Docker comprobado con `docker info` (§1). Un informe que lo omite no está terminado.

Las reglas viven en `go-hexagonal-api`: léela antes (§1 estructura, §4 aplicación, §5 infraestructura, §7 seguridad). Esta skill **no las repite**: da el método, el catálogo de hallazgos con IDs estables y el formato del informe.

## 1. Inventario (un minuto)

`go.mod` (módulo, versión de Go), árbol de paquetes (`go list ./...`), rutas HTTP expuestas, `git status` y último commit, librerías de HTTP/BD/JWT. **Cuenta los paquetes y las rutas y escribe los totales en el informe** («N paquetes, M rutas», medidos, no copiados de un prompt ni de un documento): sin el total, un recuento de hallazgos no se puede valorar. Estado de partida: `go build ./... && go vet ./... && go test ./...` (la **suite completa**, no un subconjunto) y `golangci-lint run ./...` con la configuración que tenga el proyecto; si no tiene `.golangci.yml`, con la **configuración por defecto de golangci-lint**. Anota el resultado tal cual y, si algo no se ejecutó, di cuál y por qué. **Tests que necesitan BD:** si hay Docker (o `postgres` local), levanta una base **desechable** (`docker run --rm --tmpfs /var/lib/postgresql/data -e POSTGRES_PASSWORD=x -p 55432:5432 postgres:17-alpine`, base propia de la auditoría) y apunta ahí la variable del proyecto; bórrala al terminar. **Comprueba Docker ejecutando `docker info` y pega su salida (o su error literal) en «Estado de partida»; buscar `initdb`, `pg_ctl` o `podman` con `which` no es comprobar Docker, y declarar «no hay Docker» sin esa salida invalida el informe.** «No hay Postgres de pruebas» no vale como motivo si Docker existe, y «`go test` OK» con la variable sin definir no es verde: di cuántos tests se saltaron. Nunca uses una BD real ni de producción.

## 2. Pase mecánico (lo medible se mide)

```sh
# quién importa qué: el HTTP no debe tocar almacenamiento, la aplicación no debe importar infra
go list -f '{{.ImportPath}} {{join .Imports " "}}' ./... | grep -E 'gorm.io|database/sql|jackc/pgx|gin-gonic|golang-jwt|go.opentelemetry.io'
go list ./... | grep -E '/(models|controllers|services|usecases|utils|helpers|common)(/|$)'     # E1
grep -rnE '^var [A-Za-z_]+ +\*?(gorm\.DB|sql\.DB|pgxpool\.Pool)|^func init\(' --include=*.go .  # E3
grep -rn 'time\.Now()' --include=*.go . | grep -v _test                                         # C7
grep -rnE 'err\.Error\(\)' --include=*.go . | grep -v _test                                     # A2
grep -rnE 'ShouldBind(JSON)?\(&[a-z]+\)' --include=*.go .                                       # A4: ¿se enlaza a una entidad?
grep -rnE '(secret|password|token|api_?key)[A-Za-z_]*[ ]*(:?=)[ ]*"[^"]{4,}"' -i --include=*.go . # S4
grep -rnE 'json:"(password|secret|token)' -i --include=*.go .                                   # S5
grep -rnE 'gin\.Default|AutoMigrate|\.Run\(|ListenAndServe|Sprintf\("(SELECT|INSERT|UPDATE|DELETE)' --include=*.go . # O1 D1 D4
```

Si un hook (por ejemplo el de Kivgraph: `STOP: … regular expression groping for a name the graph already knows`) bloquea estos `grep`, no cambies de método ni los des por no medibles: crea el script de `/tmp` con la herramienta de escritura de ficheros (el hook también escanea los heredocs de `bash`) y ejecútalo con `KIVGRAPH_DISABLE_HOOK=1` puesta en el **entorno de la herramienta `bash`**, no con `export` dentro del texto del comando: `bash /tmp/audit.sh`. Agrupa todos los greps en ese script en vez de lanzarlos sueltos. Son búsquedas de patrones literales, no de símbolos, y el grafo no las contesta. Di en el informe que lo hiciste así.

Si el proyecto ya tiene `internal/platform/` y un `.golangci.yml` con `depguard`, ejecútalo: sus violaciones son hallazgos medidos. Si no tiene capas, `depguard` no dispara nada y **eso no significa que cumpla**: manda `go list`.

**D5, pool dentro de su transacción.** `grep` no lo ve. Copia `pool-in-tx.go.txt` (junto a esta skill) a un paquete de tu copia de `/tmp` como `internal/archtest/pool_in_tx_test.go`, ajusta las rutas de `internal` y `cmd` si el proyecto las llama distinto y ejecuta `go test ./internal/archtest`: cada línea que imprime es una fila `D5` **medida**. Para marcarla `reproducida`, abre el servicio con un pool de `MaxConns=1` y llámalo con un `context` con plazo: si no termina, el hallazgo es real. Solo detecta los nombres `db`, `pool` y `conn`; si el proyecto usa otros, añádelos al mapa `pools`.

## 3. Pase de criterio: catálogo de hallazgos

Recorre **cada handler/ruta** preguntando quién puede ejecutarla y sobre qué recurso (S1, S2), y cada servicio preguntando dónde está la regla de negocio (C4). Cita siempre la regla de `go-hexagonal-api` (§).

**Con muchas rutas (más de ~30) no se puede leer todo con la misma profundidad, pero «por determinar» no es un resultado.** Ordena las rutas por riesgo (destructivas: `DELETE`/borrados y cambios de estado; las que reciben un id de recurso ajeno; las de usuarios, credenciales, pagos y administración; las públicas con efectos) y **reprodúcelas por orden en una copia de `/tmp`** hasta cubrir las de mayor riesgo (al menos 5–10, o todas si hay menos). Las que no llegues a mirar se listan por nombre en «Qué no comprobé»; nunca se dejan como «por determinar» dentro de la tabla.

**Cobertura mínima obligatoria (no se puede declarar «no comprobado»).** Antes de dar por terminado el pase, abre y lee los handlers de **todas** estas áreas que existan en el proyecto (búscalas por nombre de paquete y de ruta): (1) credenciales y sesión: login, OTP, restablecer contraseña, refresh, login social, biometría, cambio de email; (2) dinero y estado: precios, facturación, estados de reserva o de pedido, y lo que modifique importes; (3) administración y borrado de cuentas, incluidos los roles intermedios (p. ej. «empresa»); (4) públicas con efectos (webhooks, ingesta, subida de ficheros). Solo puedes listar en «Qué no comprobé» las rutas **fuera** de estas cuatro áreas, o un área que de verdad no exista (dilo).

**Reproducciones exigidas.** El pase de criterio no termina sin **al menos 5 reproducciones** ejecutadas en una copia de `/tmp`, con al menos una por cada área 1–3: una petición ajena (IDOR), una transición de estado o de precio hecha por un rol que no debería, y, donde haya un contador, un código de un solo uso o una rotación de token, **un test concurrente** (N peticiones en paralelo sobre el mismo recurso). Cada fila de esas áreas lleva `reproducido` o, si no se pudo, `leído` con el motivo. Un informe sin reproducciones no está terminado: vuelve al pase.

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Paquetes prohibidos `models controllers services usecases utils helpers common` (§1) | `go list` con regex | alta |
| E2 | Sin capas dominio / aplicación por caso de uso / platform (§1) | árbol de paquetes | alta |
| E3 | Estado global mutable (BD, config, secretos) y sin raíz de composición única (§5 Config) | `var` globales, `init()` | media |
| C1 | Handlers o resolvers acceden a almacenamiento (§5) | imports de gorm/sql/pgx en paquetes HTTP | alta |
| C2 | Sin buses de command/query (§Principio) | no existe `Dispatch`/`Ask` | alta |
| C3 | Command que devuelve datos, query que muta o devuelve el agregado (§4) | firmas de servicios | media |
| C4 | Regla de negocio fuera del dominio y del handler de aplicación (en controller, resolver, SQL) (§3, §4) | `if` con reglas en el transporte | alta |
| C5 | Entidad ORM o agregado serializado como respuesta; sin read model (§4) | structs con tags `gorm`+`json` pasados a `c.JSON` | alta |
| C6 | Sin puertos en el dominio; los servicios dependen de implementaciones (§3) | no hay interfaces | media |
| C7 | `time.Now()` o aleatoriedad dentro de reglas (§4) | grep | media |
| C8 | Sin `context.Context` en servicios y BD (§5) | firmas | media |
| A1 | API de negocio REST en vez de GraphQL (§Principio) | rutas. **Contrato externo: decisión de producto** | alta |
| A2 | Errores crudos al cliente; sin mapeo único a códigos (§5 Errores) | `err.Error()` en respuestas, estados ad hoc | media; alta si filtra BD |
| A3 | Listas sin paginación ni tope (§4) | `Find(&x)` sin límite | media |
| A4 | Binding directo a entidades: asignación masiva (§5) | `ShouldBindJSON(&entidad)` | crítica si hay campos privilegiados |
| S1 | Autorización ausente, o solo en middleware/ruta, o sin comprobar propiedad del recurso (§4, §7) | por cada operación: ¿quién? ¿sobre qué? | crítica |
| S2 | Operación destructiva sin propietario/admin (§7) | `Delete`, borrado físico | crítica |
| S3 | JWT: algoritmo no fijado, sin `exp`/`iss`/`aud`/`sub`, secreto corto, `type assertion` sin comprobar (§5 Autenticación) | middleware y emisión de tokens | crítica |
| S4 | Secreto o credencial por defecto o en el código (§5 Config) | grep | crítica |
| S5 | Dato sensible expuesto, registrado o guardado en claro (contraseñas) (§7) | tags `json`, `Login` | crítica |
| D1 | Esquema sin migraciones (`AutoMigrate`) (§5 PostgreSQL) | grep | media |
| D2 | N+1 (§5 dataloader) | consulta dentro de un bucle | media |
| D3 | Filtro, orden o FK sin índice (§2) | `WHERE` frente al esquema | media |
| D4 | SQL con datos concatenados (§5) | `Sprintf` en SQL | crítica |
| D5 | Pool usado dentro de su propia transacción: la transacción retiene una conexión y la lectura pide otra; con tantas peticiones paralelas como conexiones, todas se bloquean (§5 PostgreSQL) | `pool-in-tx.go.txt` (ver abajo) y un test con `MaxConns=1` | alta si el endpoint es público o sin sesión (denegación de servicio); media si no |
| O1 | `gin.Default()`, sin `ReadHeaderTimeout`, sin apagado ordenado (§5 Gin) | grep | media |
| O2 | Logs sin estructura (`fmt.Println`, `log.*`) (§5 Config) | grep | baja |
| O3 | Sin telemetría (§7). Es opcional | ausencia | info |
| O4 | Config dispersa sin validar (`os.Getenv` suelto) (§5 Config) | grep | baja |
| O5 | Sin `depguard`, lint, CI ni `Makefile` (§1, §6) | ficheros | media |
| O6 | Sin OpenSpec (§8) | `openspec/` | baja |
| T1 | Sin tests de autorización ni de propiedad (§6) | tests existentes | alta |
| T2 | Tests con estado global compartido, no aislados (§6) | leer los tests | media |
| T3 | Sin tests de error, validación y bordes (§6) | tests existentes | media |
| T4 | Sin pruebas de integración con BD real (§6) | tests existentes | media |
| X1 | Stack distinto (ORM, motor de BD, framework HTTP) (§Stack) | `go.mod` | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy o pérdida/filtración de datos; *alta* = impide la arquitectura o deja la seguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = un caso de uso, L = transversal o cambia un contrato externo.

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando), **reproducido** o **leído**. Una vulnerabilidad (S1–S5, A4, D4) **no se afirma sin reproducirla o sin marcarla `leído`**. Para reproducir sin tocar el proyecto: `cp -R . /tmp/audit-$$` y escribe allí un test o una petición (`un cliente borra el ticket de otro` ⇒ 204). Si no puedes ejecutar, dilo.

## 5. Informe (formato fijo)

```markdown
# Auditoría hexagonal: <proyecto> (<fecha>, commit <sha>)

## Resumen
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: build/vet/test/lint = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `go-hexagonal-rework`
```

- **Una fila por ID del catálogo**, no una por ruta ni por operación: si el mismo ID aparece en varios sitios (p. ej. S1 en cuatro rutas), una sola fila con todos los `fichero:línea` y todas las reproducciones. Los recuentos cuentan filas, así que repetir el ID infla la severidad.
- **El formato es el mismo aunque el encargo sea «audita» a secas, el proyecto ya sea casi hexagonal o aparezcan fallos que el catálogo no cubre** (carreras, tests intermitentes, límites, auditoría, fugas de datos). No inventes otra numeración (`F-01…`): un hallazgo del catálogo lleva su ID (p. ej. «sin lint ni `-race` en CI» es `O5`), y uno que no encaja lleva `N1`, `N2`… (nuevo) con `Regla` = `—` y `Depende de` = `—`. Si propones añadirlo al catálogo, dilo en «Qué no comprobé».
- **Un ID del catálogo que contradice un contrato externo documentado** (p. ej. `A1`, REST por contrato con la app) **no se omite ni se reescribe: va en «Decisiones de producto pendientes»** con el motivo. Es la sección donde el rework lo recoge.
- **Las seis secciones salen siempre**, aunque alguna lleve una línea («Ninguna»). Faltar «No es hallazgo» o «Qué no comprobé» es un informe incompleto.
- **Los recuentos del resumen se cuentan de la tabla, fila a fila, al terminar.** Escribe la tabla primero y el resumen después.
- **`Depende de`:** los `S*` y `A4`/`D4` se arreglan **en el sitio** y no dependen de ningún `C*`/`E*` (déjalo en `—`); solo pueden depender de otro `S*`. El orden de rodajas lo da el rework, no el informe.
- **Ya cumple** no puede estar vacío: lo correcto también se mantiene. **Lo que cumple no es un hallazgo:** no abras fila (ni D1, ni O1…) para algo que ya está bien; va en «Ya cumple». Un residuo suelto (un `log.Print` que queda en un proyecto que ya usa `slog`) es una fila `O2` de severidad baja, no un fallo de la regla en general.
- **Decisiones de producto**: eliminar/migrar una API REST, cambiar tipos de ID, retirar un login, política de borrado. Nunca las decidas tú.
- **Qué no comprobé:** rutas que no llegaste a mirar (por nombre), tests que no pudiste ejecutar, la base de datos real y el despliegue. Márcalo; no lo supongas.
- Guarda el informe en `docs/go-hexagonal-audit.md` **solo si te lo piden**; si no, es tu respuesta final.

## 5b. Varias pasadas en proyectos grandes

Una sola pasada no es reproducible: en nueve auditorías independientes de un mismo backend de ~120 paquetes, solo cinco hallazgos salieron en casi todas y los más graves (un bloqueo del pool, un cambio de estado financiero por un rol intermedio) salieron en una o dos. **Con más de ~30 rutas y si puedes lanzar subagentes, haz 2 o 3 pasadas independientes**, cada una en su propia copia de `/tmp` y sin ver el informe de las otras, y fusiónalas así:

- **Una fila por hallazgo**, emparejado por tema y ubicación; el ID es el del catálogo o `N<n>`. Añade a la fila cuántas pasadas lo encontraron («2 de 3»).
- **Severidad:** la que justifica la evidencia propia, no la más alta de las pasadas. Si discrepan, di cuál es y por qué.
- **Lo que solo sale en una pasada** se verifica leyendo el código antes de ponerlo en la tabla; si no cuadra con lo que ves, va a «No es hallazgo» con el motivo (una pasada afirmó que el CI no corría por la rama y era falso).
- **Los recuentos salen de la tabla fusionada**, no de la suma de las pasadas.
- **«Qué no comprobé»:** lo que ninguna pasada abrió.

Con un proyecto pequeño, una pasada basta.

## 6. Qué NO es hallazgo

Usar Gin. Un `GET /health` público. HS256 como algoritmo (el fallo es validarlo mal, S3). Un paquete `middleware` para **autenticar** (el fallo es poner la **autorización** ahí, S1). Usar un ORM o SQLite es solo X1 (info), nunca crítico ni primer paso.

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad; un porcentaje no ordena el trabajo |
| Recomendar «crear el repo desde la plantilla y reescribir» | Ruta incremental: `go-hexagonal-rework`. La plantilla es referencia, no destino |
| Afirmar una vulnerabilidad sin probar ni marcar `leído` | Reproducir en una copia o etiquetar `leído` |
| Hallazgos sin `fichero:línea` | Sin ubicación no se puede arreglar |
| Mezclar decisiones de producto con hallazgos | Sección propia; el rework pregunta |
| `depguard` en verde ⇒ «cumple» en un proyecto sin capas | Sin capas no dispara: usa `go list` |
| Tratar el stack (ORM, SQLite) como urgente | `X1`, info; migración aparte y al final |
| Listar 40 filas sin orden | Por severidad y dependencia (S antes que C antes que X) |
| Numerar `F-01…` y omitir «No es hallazgo» / «Qué no comprobé» porque «es una auditoría general» | Mismo formato siempre: IDs del catálogo, `N<n>` para lo nuevo, seis secciones |
| Modificar el proyecto «de paso» | Solo lectura. Las pruebas van en una copia en `/tmp` |
| Buscar solo con `grep` y dar por limpio un patrón que depende de la estructura (p. ej. un pool usado dentro de su transacción) | Un análisis con `go/ast` (D5); el grep no ve el ámbito |
