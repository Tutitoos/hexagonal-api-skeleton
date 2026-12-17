---
name: ts-hexagonal-audit
description: "MUST be used for ANY request to audit, review (security, quality, code review), validate or measure an existing TypeScript/Node backend or API, even when the request does not mention hexagonal architecture or this skill (\"audita este backend en TypeScript\", \"audit this Node service\", \"revisa la seguridad\"). Covers layering, CQRS, authorization, JWT, REST vs GraphQL surface, error handling, database access, tests, observability, with reproductions. Read-only; its fixed report format (catalog IDs, N<n> for new findings) is consumed by ts-hexagonal-rework, so read this skill before starting the audit, not after."
---

# Auditoría de un proyecto TypeScript contra `ts-hexagonal-api`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`ts-hexagonal-rework`) lo consume.**

**Tres reglas inamovibles, desde el primer minuto (el resto del documento las desarrolla):**
1. **Numeración:** cada fila lleva un ID del catálogo (§3: `S1`, `C7`, `O5`…) o, si no encaja, `N1`, `N2`… **Nunca** `F-01`, `H1`, `A-1` ni otra serie.
2. **Secciones:** el informe lleva siempre las seis de §5 (Resumen, Hallazgos, Ya cumple, No es hallazgo, Decisiones de producto pendientes, Qué no comprobé) **y termina con «Siguiente paso: `ts-hexagonal-rework`»** (una prueba lo omitió).
3. **Reproducir y cubrir:** las reproducciones y la cobertura mínima de §3, con Docker comprobado con `docker info`. Un informe que lo omite no está terminado.

Las reglas viven en `ts-hexagonal-api`: léela antes (§1 estructura, §4 aplicación, §5 infraestructura, §7 seguridad). Esta skill **no las repite**: da el método, el catálogo con IDs estables (los mismos que `go-hexagonal-audit`) y el formato del informe.

## 1. Inventario (un minuto)

`package.json` (gestor, scripts, dependencias de HTTP/BD/JWT/ORM), versión de Node y de TypeScript, `tsconfig.json` (¿`strict`?), árbol de `src/`, rutas HTTP expuestas, `git status` y último commit, ficheros `.env*` versionados (`git ls-files`). Estado de partida con los scripts **que el proyecto ya define** (`typecheck`/`tsc --noEmit`, `lint`, `test`, `build`), **sin tocar su configuración**; anota el resultado tal cual. Si no hay `node_modules`, instala en una copia de `/tmp`, no en el proyecto.

## 2. Pase mecánico (lo medible se mide)

```sh
find src -type d | grep -E '/(models|controllers|services|usecases|utils|helpers|common)$'                          # E1
grep -rnE "from ['\"](pg|mysql2?|sqlite3|better-sqlite3|typeorm|sequelize|@prisma/client|mongoose|knex)['\"]|node:sqlite" --include=*.ts --include=*.js src   # C1 ¿quién importa la BD?
grep -rnE '^(export )?(let|var) |^(export )?const [A-Za-z_]+ *= *(new (Map|Set)|\{\}|\[\])' --include=*.ts --include=*.js src # E3 estado global
grep -rnE 'new Date\(|Date\.now\(|randomUUID\(|Math\.random' --include=*.ts --include=*.js src | grep -v test          # C7
grep -rnE '(err|error|e)\.(message|stack)|status\(500\)' --include=*.ts --include=*.js src                         # A2
grep -rnE '\.\.\.req\.body|Object\.assign\([^,]+, *req\.body|insert\([^)]*req\.body' --include=*.ts --include=*.js src # A4
grep -rnE '(secret|password|token|api_?key)[A-Za-z_]*[ ]*[:=][ ]*["'"'"'][^"'"'"']{4,}["'"'"']' -i --include=*.ts --include=*.js src # S4
grep -rnE 'jwt\.(sign|verify)\(|jwtVerify|SignJWT' --include=*.ts --include=*.js src                                # S3
grep -rnE '(SELECT|INSERT|UPDATE|DELETE)[^;`"'"'"']*(\$\{|["'"'"'] *\+)' -i --include=*.ts --include=*.js src        # D4
grep -rnE 'console\.(log|error|warn|info)' --include=*.ts --include=*.js src                                        # O2 S5
grep -rnE '\.listen\(|helmet|express\.json\(|SIGTERM|headersTimeout|requestTimeout' --include=*.ts --include=*.js src # O1
git ls-files | grep -E '(^|/)\.env'; ls .oxlintrc* .eslintrc* eslint.config.* biome.json* .github/workflows 2>&1      # S4 O5
```

Si un hook (por ejemplo el de Kivgraph: `STOP: … regular expression groping for a name the graph already knows`) bloquea estos `grep`, no cambies de método ni los des por no medibles: crea el script de `/tmp` con la herramienta de escritura de ficheros (el hook también escanea los heredocs de `bash`) y ejecútalo con `KIVGRAPH_DISABLE_HOOK=1` puesta en el **entorno de la herramienta `bash`**, no con `export` dentro del texto del comando. Agrupa todos los greps en ese script y di en el informe que lo hiciste así.

Si el entorno bloquea `grep` en la herramienta `bash` (pide usar la de búsqueda), lanza los mismos patrones con esa herramienta. Si tampoco es posible, lee enteros los ficheros de `src/` (un proyecto pequeño cabe) y **dilo** en «Qué no comprobé»: el catálogo se cubre igual, pero la etiqueta es `leído`, no `medido`.

Si el proyecto ya tiene `src/domain`, `src/platform` y `scripts/gates/check-architecture.ts`, ejecútalo (`pnpm arch:check`): sus violaciones son hallazgos medidos. Sin capas la puerta no dispara nada y **eso no significa que cumpla**: manda el árbol y los imports.

## 3. Pase de criterio: catálogo de hallazgos

Recorre **cada ruta/handler** preguntando quién puede ejecutarla y sobre qué recurso (S1, S2), y cada servicio preguntando dónde está la regla de negocio (C4). Cita siempre la regla de `ts-hexagonal-api` (§).

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Carpetas prohibidas `models controllers services usecases utils helpers common` (§1) | `find` | alta |
| E2 | Sin capas dominio / aplicación por caso de uso / platform (§1) | árbol de `src/` | alta |
| E3 | Estado global mutable (BD, config, caché, usuario actual) y sin raíz de composición única (§5 Config) | `let`/objetos a nivel de módulo | media |
| C1 | Rutas o resolvers acceden a almacenamiento (§5) | imports de BD/ORM en ficheros de rutas | alta |
| C2 | Sin buses de command/query (§Principio) | no existe `dispatch`/`ask` | alta |
| C3 | Command que devuelve datos, query que muta o devuelve el agregado (§4) | firmas de servicios | media |
| C4 | Regla de negocio fuera del dominio y del handler de aplicación (en controller, resolver, SQL) (§3, §4) | `if` con reglas en el transporte | alta |
| C5 | Fila de BD o entidad serializada como respuesta; sin read model (§4) | `res.json(row)` | alta |
| C6 | Sin puertos en el dominio; los servicios dependen de implementaciones (§3) | no hay interfaces | media |
| C7 | `new Date()`, `Date.now()`, `randomUUID()` o aleatoriedad dentro de reglas (§3) | grep | media |
| C8 | Sin cancelación ni contexto de petición en servicios y BD, ni timeouts (§5) | firmas | media |
| A1 | API de negocio REST en vez de GraphQL (§Principio) | rutas. **Contrato externo: decisión de producto** | alta |
| A2 | Errores crudos al cliente (`err.message`, stack); sin mapeo único a códigos (§5 Errores) | grep, estados ad hoc | media; alta si filtra BD |
| A3 | Listas sin paginación ni tope (§4) | consultas sin `LIMIT` | media |
| A4 | Binding directo del cuerpo a la entidad o al `INSERT`: asignación masiva (§5) | `...req.body` | crítica si hay campos privilegiados |
| S1 | Autorización ausente, o solo en middleware/ruta, o sin comprobar propiedad del recurso (§4, §7) | por cada operación: ¿quién? ¿sobre qué? | crítica |
| S2 | Operación destructiva sin propietario/admin (§7) | `DELETE`, borrado físico | crítica |
| S3 | JWT: algoritmo no fijado, sin `exp`/`iss`/`aud`/`sub`, secreto corto o por defecto, claims sin validar (§5 Autenticación) | emisión y verificación de tokens | crítica |
| S4 | Secreto o credencial por defecto, en el código o en un `.env` versionado (§5 Config) | grep, `git ls-files` | crítica |
| S5 | Dato sensible expuesto, registrado o guardado en claro (contraseñas) (§7) | respuestas de login y de usuarios | crítica |
| D1 | Esquema sin migraciones (`CREATE TABLE IF NOT EXISTS` al arrancar, `sync()`) (§5 PostgreSQL) | grep | media |
| D2 | N+1 (§5 dataloader) | consulta dentro de un bucle | media |
| D3 | Filtro, orden o FK sin índice (§2) | `WHERE` frente al esquema | media |
| D4 | SQL con datos concatenados o en plantillas (§5) | grep | crítica |
| D5 | Pool o cliente usado dentro de su propia transacción: retiene una conexión y pide otra; con tantas peticiones paralelas como el tamaño del pool, se bloquean todas (§5) | leer cada callback de transacción y un test con el pool a una conexión | alta si el endpoint es público; media si no |
| O1 | Servidor sin timeouts, sin límite de cuerpo, sin cabeceras de seguridad, sin apagado ordenado (§5 Hono) | grep | media |
| O2 | Logs sin estructura (`console.log`), que además registran cabeceras o cuerpos (§5 Config) | grep | baja; alta si registra credenciales |
| O3 | Sin telemetría (§7). Es opcional | ausencia | info |
| O4 | Config dispersa sin validar (`process.env` suelto) (§5 Config) | grep | baja |
| O5 | Sin puerta de arquitectura/lint, formateador, CI ni scripts de verificación (§1, §6) | ficheros | media |
| O6 | Sin OpenSpec (§8) | `openspec/` | baja |
| T1 | Sin tests de autorización ni de propiedad (§6) | tests existentes | alta |
| T2 | Tests con estado global compartido, no aislados (§6) | leer los tests | media |
| T3 | Sin tests de error, validación y bordes (§6) | tests existentes | media |
| T4 | Sin pruebas de integración con BD real (§6) | tests existentes | media |
| X1 | Stack distinto (otro framework HTTP, ORM, motor de BD, CommonJS) (§Stack) | `package.json` | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy o pérdida/filtración de datos; *alta* = impide la arquitectura o deja la seguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = un caso de uso, L = transversal o cambia un contrato externo.

**Cobertura mínima obligatoria (no se puede declarar «no comprobado»).** Antes de dar por terminado el pase, abre y lee los handlers de **todas** estas áreas que existan en el proyecto (búscalas por nombre de módulo y de ruta): (1) credenciales y sesión: login, OTP, restablecer contraseña, refresh, login social, biometría, cambio de email; (2) dinero y estado: precios, facturación, estados de reserva o de pedido, y lo que modifique importes; (3) administración y borrado de cuentas, incluidos los roles intermedios (p. ej. «empresa»); (4) públicas con efectos (webhooks, ingesta, subida de ficheros). Solo puedes listar en «Qué no comprobé» las rutas **fuera** de estas cuatro áreas, o un área que de verdad no exista (dilo).

**Reproducciones exigidas.** El pase de criterio no termina sin **al menos 5 reproducciones** ejecutadas en una copia de `/tmp`, con al menos una por cada área 1–3: una petición ajena (IDOR), una transición de estado o de precio hecha por un rol que no debería, y, donde haya un contador, un código de un solo uso o una rotación de token, **un test concurrente** (N peticiones en paralelo sobre el mismo recurso). Cada fila de esas áreas lleva `reproducido` o, si no se pudo, `leído` con el motivo. Un informe sin reproducciones no está terminado: vuelve al pase.

**Base de datos para reproducir.** «No hay base de datos» solo se afirma tras ejecutar `docker info` y pegar su salida en el informe. Si Docker responde, levanta un Postgres desechable (`docker run --tmpfs …`), apunta los tests de integración que el proyecto salta (`skipIf(!connection)` y similares) y córrelos: un `test` en verde con decenas de tests saltados no es un verde. Bórralo al terminar.

**Antes de dar por limpio un patrón que depende del ámbito, no basta `grep`.** Un pool o cliente global usado dentro de su propia transacción (con Drizzle: `db.select()` dentro de `db.transaction(async (tx) => …)`; con `pg`: `pool.query` entre `BEGIN` y `COMMIT` de un `client`) retiene una conexión y pide otra: con tantas peticiones paralelas como el tamaño del pool, se bloquean todas. Búscalo leyendo cada callback de transacción y repórtalo como `D5` (alta si el endpoint es público; media si no). El rework lo arregla pasando `tx`, con un test con el pool a una conexión en rojo antes.

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando que ejecutaste), **reproducido** (un test o una petición tuya mostró el efecto) o **leído** (lo viste en el código). Leer un `DELETE` sin dueño es `leído`, aunque suene a certeza; `reproducido` exige haberlo ejecutado. Una vulnerabilidad (S1–S5, A4, D4) **no se afirma sin reproducirla o sin marcarla `leído`**. Reproduce sin tocar el proyecto: `cp -R . /tmp/audit-$$` (sin `node_modules`; instala allí) y escribe un test o una petición (`un cliente borra el ticket de otro` ⇒ 204; `?q=' OR 1=1--` devuelve todo; un token sin `exp` sigue valiendo). Si no puedes ejecutar, dilo.

## 5. Informe (formato fijo)

```markdown
# Auditoría hexagonal: <proyecto> (<fecha>, commit <sha>)

## Resumen
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: typecheck/lint/test/build = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `ts-hexagonal-rework`
```

- **Una fila por ID del catálogo**, no una por ruta ni por operación: si el mismo ID aparece en varios sitios (p. ej. S1 en cuatro rutas), una sola fila con todos los `fichero:línea` y todas las reproducciones. Los recuentos cuentan filas, así que repetir el ID infla la severidad.
- **El formato es el mismo aunque el encargo sea «audita» a secas, el proyecto ya sea casi hexagonal o aparezcan fallos que el catálogo no cubre** (carreras, tests intermitentes, límites, auditoría, fugas de datos). No inventes otra numeración (`F-01…`): un hallazgo del catálogo lleva su ID (p. ej. «sin lint ni CI» es `O5`), y uno que no encaja lleva `N1`, `N2`… (nuevo) con `Regla` = `—` y `Depende de` = `—`. Si propones añadirlo al catálogo, dilo en «Qué no comprobé».
- **Un ID del catálogo que contradice un contrato externo documentado** (p. ej. `A1`, REST por contrato con la app) **no se omite ni se reescribe: va en «Decisiones de producto pendientes»** con el motivo. Es la sección donde el rework lo recoge.
- **Las seis secciones salen siempre**, aunque alguna lleve una línea («Ninguna»). Faltar «No es hallazgo» o «Qué no comprobé» es un informe incompleto. El informe **termina** con «Siguiente paso: `ts-hexagonal-rework`».
- **La tabla lleva siempre las nueve columnas, en este orden:** `ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de`. No quites ni renombres ninguna: el rework lee `Regla` y `Depende de` para ordenar las rodajas. Para un `N<n>` las dos van a `—`; para un `S*`, `Depende de` es `—`.
- **Los recuentos del resumen se cuentan de la tabla, fila a fila, al terminar.** Escribe la tabla primero y el resumen después.
- **`Depende de`:** los `S*`, `A4` y `D4` se arreglan **en el sitio** y no dependen de ningún `C*`/`E*` (déjalo en `—`); solo pueden depender de otro `S*`. El orden de rodajas lo da el rework, no el informe.
- **Ya cumple** no puede estar vacío: lo correcto también se mantiene.
- **Decisiones de producto**: eliminar/migrar una API REST, cambiar tipos de ID, retirar un login, política de borrado. Nunca las decidas tú.
- **Qué no comprobé:** casi siempre la base de datos real y el entorno de despliegue. Márcalo; no lo supongas.
- Un **secreto real versionado está comprometido**: dilo y pide su rotación como acción del propietario.
- Guarda el informe en `docs/ts-hexagonal-audit.md` **solo si te lo piden**; si no, es tu respuesta final.

## 5b. Varias pasadas en proyectos grandes

Una sola pasada no es reproducible: en nueve auditorías independientes de un mismo backend de ~120 paquetes, solo cinco hallazgos salieron en casi todas y los más graves salieron en una o dos. **Con más de ~30 rutas y si puedes lanzar subagentes, haz 2 o 3 pasadas independientes**, cada una en su propia copia de `/tmp` y sin ver el informe de las otras, y fusiónalas así:

- **Una fila por hallazgo**, emparejado por tema y ubicación; el ID es el del catálogo o `N<n>`. Añade a la fila cuántas pasadas lo encontraron («2 de 3»).
- **Severidad:** la que justifica la evidencia propia, no la más alta de las pasadas. Si discrepan, di cuál es y por qué.
- **Lo que solo sale en una pasada** se verifica leyendo el código antes de ponerlo en la tabla; si no cuadra con lo que ves, va a «No es hallazgo» con el motivo.
- **Los recuentos salen de la tabla fusionada**, no de la suma de las pasadas.
- **«Qué no comprobé»:** lo que ninguna pasada abrió.

Con un proyecto pequeño, una pasada basta.

## 6. Qué NO es hallazgo

Usar Express (o Fastify, Hono…): el framework HTTP solo entra en `X1`, nunca como crítico ni primer paso. Un `GET /health` público. HS256 como algoritmo (el fallo es validarlo mal, S3). Un `middleware/auth` que **autentica** y rellena `req.user` (el fallo es poner la **autorización** ahí, S1). SQL **parametrizado** donde lo esté (la inyección es solo donde se concatena, D4). Usar `node:sqlite` o un ORM es solo `X1`. Un fichero `.env.example` sin secretos reales.

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad; un porcentaje no ordena el trabajo |
| Recomendar «crear el repo desde la plantilla y reescribir» | Ruta incremental: `ts-hexagonal-rework`. La plantilla es referencia, no destino |
| Afirmar una vulnerabilidad sin probar ni marcar `leído` | Reproducir en copia o etiquetar `leído` |
| Hallazgos sin `fichero:línea` | Sin ubicación no se puede arreglar |
| Mezclar decisiones de producto con hallazgos | Sección propia; el rework pregunta |
| Etiquetar `reproducido` algo que solo leíste | `reproducido` exige haberlo ejecutado |
| Contar mal el resumen | Se cuenta de la tabla |
| Tratar el framework o la BD como urgente | `X1`, info; migración aparte y al final |
| Listar 40 filas sin orden | Por severidad y dependencia (S antes que C antes que X) |
| Numerar `F-01…` y omitir «No es hallazgo» / «Qué no comprobé» porque «es una auditoría general» | Mismo formato siempre: IDs del catálogo, `N<n>` para lo nuevo, seis secciones |
| Dejar fuera las columnas `Regla` y `Depende de` porque «ya hay muchas» | Las nueve columnas siempre; el rework las consume |
| Modificar el proyecto «de paso» (incluida una instalación en su carpeta) | Solo lectura. Las pruebas van en una copia en `/tmp` |
