---
name: rust-hexagonal-audit
description: "MUST be used for ANY request to audit, review (security, quality, code review), validate or measure an existing Rust backend, API or control plane, even when the request does not mention hexagonal architecture or this skill (\"audita este proyecto en Rust\", \"audit this Rust service\", \"revisa la seguridad\"). Covers crate layering, CQRS, authorization, JWT, REST vs GraphQL surface, error handling, database access, tests, observability, with reproductions. Read-only; its fixed report format (catalog IDs, N<n> for new findings) is consumed by rust-hexagonal-rework, so read this skill before starting the audit, not after."
---

# Auditoría de un proyecto Rust contra `rust-hexagonal-api`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`rust-hexagonal-rework`) lo consume.**

**Tres reglas inamovibles, desde el primer minuto (el resto del documento las desarrolla):**
1. **Numeración:** cada fila lleva un ID del catálogo (§3: `S1`, `C7`, `O5`…) o, si no encaja, `N1`, `N2`… **Nunca** `F-01`, `H1`, `A-1` ni otra serie.
2. **Secciones:** el informe lleva siempre las seis de §5 (Resumen, Hallazgos, Ya cumple, No es hallazgo, Decisiones de producto pendientes, Qué no comprobé) y el cierre «Siguiente paso: `rust-hexagonal-rework`».
3. **Reproducir y cubrir:** las reproducciones y la cobertura mínima de §3, con Docker comprobado con `docker info`. Un informe que lo omite no está terminado.

Las reglas viven en `rust-hexagonal-api`: léela antes (§1 estructura, §4 aplicación, §5 infraestructura, §7 seguridad). Esta skill **no las repite**: da el método, el catálogo con IDs estables (los mismos que `go-hexagonal-audit` y `ts-hexagonal-audit`) y el formato del informe.

## 1. Inventario (un minuto)

`Cargo.toml` (¿workspace? miembros, edición, versión de Rust), `cargo metadata --format-version 1 --no-deps` (crates y dependencias), árbol de módulos, rutas HTTP expuestas, `git status` y último commit, librerías de HTTP/BD/JWT. **Cuenta los crates, módulos de primer nivel y rutas y escribe los totales en el informe**: sin el total, un recuento de hallazgos no se puede valorar. Estado de partida con la configuración que tenga el proyecto: `cargo build --workspace`, `cargo test --workspace` (suite completa; di qué no se pudo ejecutar, p. ej. tests con BD) y `cargo clippy --workspace --all-targets` (con la configuración por defecto si no tiene `[lints]` ni `clippy.toml`); `cargo fmt --check`. **No cambies su configuración**; anota el resultado tal cual. Si `cargo` no encuentra `clippy`/`rustfmt` (shims rotos), invoca los binarios del toolchain directamente y dilo.

## 2. Pase mecánico (lo medible se mide)

Usa la herramienta de búsqueda; si el entorno solo deja `grep` por `bash`, agrupa los patrones en un script de `/tmp` creado con la herramienta de escritura de ficheros y ejecútalo (y si un hook bloquea las expresiones regulares, pon la variable de desactivación en el **entorno** de la herramienta, no con `export` dentro del texto). Di en el informe cómo lo hiciste. Si no puedes buscar, lee los ficheros enteros y etiqueta `leído`.

```text
carpetas/módulos prohibidos (models controllers services usecases utils helpers common)      E1
dependencias de infraestructura en el dominio o la aplicación: sqlx|actix|axum|rusqlite|diesel|sea-orm|jsonwebtoken|opentelemetry   C1 E2
static Mutex|OnceLock|lazy_static|static mut|thread_local con conexión o config               E3
SystemTime::now|Instant::now|Utc::now|OffsetDateTime::now_utc|Uuid::new_v4|rand::             C7
to_string()|{:?}|format!("{e") con error en una respuesta HTTP                              A2
web::Json<Entidad>|Json<Entidad>|Deserialize sobre el struct de BD (asignación masiva)        A4
secret|password|token|api_key = "literal"                                                    S4
Serialize sobre structs con password                                                          S5
format!("SELECT|INSERT|UPDATE|DELETE ...{}")  /  concat con datos de la petición             D4
println!|eprintln!|dbg!|log::                                                                 O2
.unwrap()|.expect(|panic!  fuera de tests (en handlers: un 500 o caída por entrada del cliente)   O4
Validation::new|validate_exp|decode::<                                                        S3
CREATE TABLE IF NOT EXISTS en código de arranque                                              D1
.env versionado: git ls-files | .env                                                          S4
```

Si el proyecto ya tiene un test de arquitectura (`cargo test -p api --test architecture` o equivalente) o `cargo deny`/`cargo-modules`, ejecútalo: sus violaciones son hallazgos medidos. Sin crates/capas no dispara nada y **eso no significa que cumpla**: manda el árbol y los `use`.

## 3. Pase de criterio: catálogo de hallazgos

Recorre **cada ruta/handler** preguntando quién puede ejecutarla y sobre qué recurso (S1, S2), y cada servicio preguntando dónde está la regla de negocio (C4). Cita siempre la regla de `rust-hexagonal-api` (§).

**Con muchas rutas (más de ~30) no se puede leer todo con la misma profundidad, pero «por determinar» no es un resultado.** Ordena las rutas por riesgo (destructivas: borrados y cambios de estado; las que reciben un id de recurso ajeno; usuarios, credenciales, pagos y administración; las públicas con efectos) y **reprodúcelas por orden en una copia de `/tmp`** hasta cubrir las de mayor riesgo (al menos 5–10, o todas si hay menos). Las que no mires se listan por nombre en «Qué no comprobé».

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Módulos/carpetas prohibidos `models controllers services usecases utils helpers common` (§1) | árbol | alta |
| E2 | Sin capas dominio / aplicación por caso de uso / platform; un único crate o módulos sin dirección de dependencias (§1) | `cargo metadata`, árbol | alta |
| E3 | Estado global mutable (BD, config, secretos) y sin raíz de composición única (§5 Config) | `static`, `OnceLock` | media |
| C1 | Handlers o resolvers acceden a almacenamiento (§5) | `use sqlx/rusqlite` en módulos HTTP | alta |
| C2 | Sin buses de command/query (§Principio) | no existe `dispatch`/`ask` | alta |
| C3 | Command que devuelve datos, query que muta o devuelve el agregado (§4) | firmas | media |
| C4 | Regla de negocio fuera del dominio y del handler de aplicación (§3, §4) | `if` con reglas en el transporte | alta |
| C5 | Fila de BD o entidad serializada como respuesta; sin read model (§4) | `Serialize` en structs de BD devueltos en `Json` | alta |
| C6 | Sin puertos (traits) en el dominio; los servicios dependen de implementaciones (§3) | no hay traits | media |
| C7 | Reloj, ids o aleatoriedad dentro de reglas (§3) | grep | media |
| C8 | Sin cancelación ni timeouts: handlers y BD sin `Context`/`CancellationToken` ni límite de tiempo (§5) | firmas | media |
| A1 | API de negocio REST en vez de GraphQL (§Principio) | rutas. **Contrato externo: decisión de producto** | alta |
| A2 | Errores crudos al cliente; sin mapeo único a códigos (§5 Errores) | `to_string()`/`{:?}` en respuestas, estados ad hoc | media; alta si filtra BD |
| A3 | Listas sin paginación ni tope (§4) | consultas sin `LIMIT` | media |
| A4 | Deserialización directa a entidades: asignación masiva (§5) | `Json<Entidad>` | crítica si hay campos privilegiados |
| S1 | Autorización ausente, o solo en guard/middleware/ámbito de rutas, o sin comprobar propiedad (§4, §7) | por cada operación: ¿quién? ¿sobre qué? | crítica |
| S2 | Operación destructiva sin propietario/admin (§7) | `DELETE`, borrado físico | crítica |
| S3 | JWT: algoritmo no fijado, `exp` no exigido (`validate_exp = false`), sin `iss`/`aud`/`sub`, secreto corto o por defecto (§5 Autenticación) | emisión y verificación | crítica |
| S4 | Secreto o credencial por defecto, en el código o en un `.env` versionado (§5 Config) | grep, `git ls-files` | crítica |
| S5 | Dato sensible expuesto, registrado o guardado en claro (contraseñas) (§7) | `Serialize`, login | crítica |
| D1 | Esquema sin migraciones (DDL al arrancar) (§5 PostgreSQL) | grep | media |
| D2 | N+1 (§5 dataloader) | consulta dentro de un bucle | media |
| D3 | Filtro, orden o FK sin índice (§2) | `WHERE` frente al esquema | media |
| D4 | SQL con datos concatenados (`format!`) (§5) | grep | crítica |
| D5 | `PgPool` usado dentro de su propia transacción: retiene una conexión y pide otra; con tantas peticiones paralelas como el tamaño del pool, se bloquean todas (§5) | leer cada función con `begin()` y un test con el pool a una conexión | alta si el endpoint es público; media si no |
| O1 | Servidor sin límite de cuerpo, timeouts, cabeceras de seguridad ni apagado ordenado (§5 Axum) | grep | media |
| O2 | Logs sin estructura (`println!`) y que registran cabeceras o cuerpos (§5 Config) | grep | baja; alta si registra credenciales |
| O3 | Sin telemetría (§7). Es opcional | ausencia | info |
| O4 | Config dispersa sin validar (`std::env::var` suelto), o `unwrap`/`expect` en handlers que tumban el proceso con entrada del cliente (§5 Config) | grep | baja; alta si el cliente puede provocarlo |
| O5 | Sin test de arquitectura/lints (`[lints]`, clippy), rustfmt, CI (§1, §6) | ficheros | media |
| O6 | Sin OpenSpec (§8) | `openspec/` | baja |
| T1 | Sin tests de autorización ni de propiedad (§6) | tests existentes | alta |
| T2 | Tests con estado global compartido, no aislados (§6) | leer los tests | media |
| T3 | Sin tests de error, validación y bordes (§6) | tests existentes | media |
| T4 | Sin pruebas de integración con BD real (§6) | tests existentes | media |
| X1 | Stack distinto (actix, ORM, SQLite, REST) (§Stack) | `Cargo.toml` | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy o pérdida/filtración de datos; *alta* = impide la arquitectura o deja la seguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = un caso de uso, L = transversal o cambia un contrato externo.

**Cobertura mínima obligatoria (no se puede declarar «no comprobado»).** Antes de dar por terminado el pase, abre y lee los handlers de **todas** estas áreas que existan en el proyecto (búscalas por nombre de módulo y de ruta): (1) credenciales y sesión: login, OTP, restablecer contraseña, refresh, login social, biometría, cambio de email, tokens de servicio, firma de dispositivos; (2) dinero y estado: precios, facturación, estados de pedido, cuotas y lo que modifique importes o límites; (3) administración, roles intermedios y borrado de cuentas u organizaciones; (4) públicas con efectos (webhooks, ingesta, subida de ficheros, solicitudes anónimas). Solo puedes listar en «Qué no comprobé» las rutas **fuera** de estas cuatro áreas, o un área que de verdad no exista (dilo). **Un módulo que solo has buscado con `grep` o leído a medias no cuenta como abierto.**

**Reproducciones exigidas.** El pase de criterio no termina sin **al menos 5 reproducciones** ejecutadas en una copia de `/tmp` (una sola copia compilada: compilar tarda), con al menos una por cada área 1–3: una petición ajena (IDOR), una transición de estado o de límite hecha por un rol que no debería, y, donde haya un contador, un código de un solo uso, un nonce o una rotación de token, **un test concurrente** (N peticiones en paralelo sobre el mismo recurso). Cada fila de esas áreas lleva `reproducido` o, si no se pudo, `leído` con el motivo. Un informe sin reproducciones no está terminado: vuelve al pase.

**Base de datos para reproducir.** «No hay base de datos» solo se afirma tras ejecutar `docker info` y pegar su salida en el informe. Si Docker responde, levanta un Postgres desechable (`docker run --tmpfs …`), corre los tests de integración que el proyecto salta o ignora y cuenta los `ignored`: un `cargo test` en verde con tests ignorados no es un verde. Bórralo al terminar.

**Antes de dar por limpio un patrón que depende del ámbito, no basta `grep`.** Un `PgPool` usado dentro de su propia transacción (`pool.begin()` y, antes del `commit`, `.execute(&pool)` o `.fetch_*(&pool)`) retiene una conexión y pide otra: con tantas peticiones paralelas como el tamaño del pool, se bloquean todas. Búscalo leyendo cada función con `begin()` y repórtalo como `D5` (alta si el endpoint es público; media si no). El rework lo arregla pasando `&mut *tx`, con un test con el pool a una conexión en rojo antes.

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando que ejecutaste), **reproducido** (un test o una petición tuya mostró el efecto) o **leído** (lo viste en el código). Leer un `DELETE` sin dueño es `leído`; `reproducido` exige haberlo ejecutado. Una vulnerabilidad (S1–S5, A4, D4) **no se afirma sin reproducirla o sin marcarla `leído`**. Reproduce sin tocar el proyecto: `cp -R` a `/tmp` **sin `target/`** y levanta allí el servicio con una BD temporal, o escribe un test; si no puedes ejecutar, dilo. Compilar una copia tarda: haz **una** copia y reproduce todo en ella.

## 5. Informe (formato fijo)

```markdown
# Auditoría hexagonal: <proyecto> (<fecha>, commit <sha>)

## Resumen
Totales: N crates, N módulos, N rutas.
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: build/test/clippy/fmt = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `rust-hexagonal-rework`
```

- **Una fila por ID del catálogo**, no una por ruta ni por operación: si el mismo ID aparece en varios sitios (p. ej. S1 en cuatro rutas), una sola fila con todos los `fichero:línea` y todas las reproducciones. Los recuentos cuentan filas, así que repetir el ID infla la severidad.
- **El formato es el mismo aunque el encargo sea «audita» a secas, el proyecto ya sea casi hexagonal o aparezcan fallos que el catálogo no cubre** (carreras, tests intermitentes, límites, auditoría, fugas de datos). No inventes otra numeración (`F-01…`): un hallazgo del catálogo lleva su ID (p. ej. «sin clippy ni CI» es `O5`), y uno que no encaja lleva `N1`, `N2`… (nuevo) con `Regla` = `—` y `Depende de` = `—`. Si propones añadirlo al catálogo, dilo en «Qué no comprobé».
- **Un ID del catálogo que contradice un contrato externo documentado** (p. ej. `A1`, REST por contrato con la app) **no se omite ni se reescribe: va en «Decisiones de producto pendientes»** con el motivo. Es la sección donde el rework lo recoge.
- **Las seis secciones salen siempre**, aunque alguna lleve una línea («Ninguna»). Faltar «No es hallazgo» o «Qué no comprobé» es un informe incompleto. El informe **termina** con «Siguiente paso: `rust-hexagonal-rework`».
- **La tabla lleva siempre las nueve columnas, en este orden:** `ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de`. No quites ni renombres ninguna: el rework lee `Regla` y `Depende de` para ordenar las rodajas. Para un `N<n>` las dos van a `—`; para un `S*`, `Depende de` es `—`.
- **Los recuentos del resumen se cuentan de la tabla, fila a fila, al terminar.** Escribe la tabla primero y el resumen después.
- **`Depende de`:** los `S*`, `A4` y `D4` se arreglan **en el sitio** y no dependen de ningún `C*`/`E*` (déjalo en `—`); solo pueden depender de otro `S*`.
- **Ya cumple** no puede estar vacío, y **lo que cumple no es un hallazgo**: no abras fila para algo que ya está bien. Un residuo suelto (un `println!` en un proyecto que ya usa `tracing`) es una fila `O2` baja.
- **Decisiones de producto**: eliminar/migrar una API REST, cambiar tipos de ID, retirar un login, política de borrado. Nunca las decidas tú.
- **Qué no comprobé:** rutas no miradas (por nombre), tests que no pudiste ejecutar, la base de datos real y el despliegue.
- Un **secreto real versionado está comprometido**: dilo y pide su rotación como acción del propietario.
- Guarda el informe en `docs/rust-hexagonal-audit.md` **solo si te lo piden**; si no, es tu respuesta final.

## 5b. Varias pasadas en proyectos grandes

Una sola pasada no es reproducible: en nueve auditorías independientes de un mismo backend de ~120 paquetes, solo cinco hallazgos salieron en casi todas y los más graves salieron en una o dos. **Con más de ~30 rutas y si puedes lanzar subagentes, haz 2 o 3 pasadas independientes**, cada una en su propia copia de `/tmp` y sin ver el informe de las otras, y fusiónalas así:

- **Una fila por hallazgo**, emparejado por tema y ubicación; el ID es el del catálogo o `N<n>`. Añade a la fila cuántas pasadas lo encontraron («2 de 3»).
- **Severidad:** la que justifica la evidencia propia, no la más alta de las pasadas. Si discrepan, di cuál es y por qué.
- **Lo que solo sale en una pasada** se verifica leyendo el código antes de ponerlo en la tabla; si no cuadra con lo que ves, va a «No es hallazgo» con el motivo.
- **Los recuentos salen de la tabla fusionada**, no de la suma de las pasadas.
- **«Qué no comprobé»:** lo que ninguna pasada abrió.

Con un proyecto pequeño, una pasada basta.

## 6. Qué NO es hallazgo

Usar actix-web, axum o cualquier otro framework HTTP: solo entra en `X1`, nunca como crítico ni primer paso. Un `GET /health` público. HS256 como algoritmo (el fallo es validarlo mal, S3). Un middleware o extractor que **autentica** y rellena la identidad (el fallo es poner la **autorización** ahí, S1). SQL **parametrizado** donde lo esté (la inyección es solo donde se concatena, D4). Usar rusqlite u otro motor es solo `X1`. `unwrap` en tests. Un `.env.example` sin secretos reales.

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad; un porcentaje no ordena el trabajo |
| Recomendar «crear el repo desde la plantilla y reescribir» | Ruta incremental: `rust-hexagonal-rework`. La plantilla es referencia, no destino |
| Afirmar una vulnerabilidad sin probar ni marcar `leído` | Reproducir en copia o etiquetar `leído` |
| Etiquetar `reproducido` algo que solo leíste | `reproducido` exige haberlo ejecutado |
| Hallazgos sin `fichero:línea` | Sin ubicación no se puede arreglar |
| Mezclar decisiones de producto con hallazgos | Sección propia; el rework pregunta |
| Test de arquitectura en verde ⇒ «cumple» en un proyecto sin capas | Sin capas no dispara: manda `cargo metadata` y los `use` |
| Tratar el stack (framework, SQLite) como urgente | `X1`, info; migración aparte y al final |
| Contar mal el resumen | Se cuenta de la tabla |
| Numerar `F-01…` y omitir «No es hallazgo» / «Qué no comprobé» porque «es una auditoría general» | Mismo formato siempre: IDs del catálogo, `N<n>` para lo nuevo, seis secciones |
| Dejar fuera las columnas `Regla` y `Depende de` porque «ya hay muchas» | Las nueve columnas siempre; el rework las consume |
| Modificar el proyecto «de paso» (incluido `Cargo.lock` o `target/`) | Solo lectura. Las pruebas van en una copia en `/tmp`; comprueba `git status` al terminar |
