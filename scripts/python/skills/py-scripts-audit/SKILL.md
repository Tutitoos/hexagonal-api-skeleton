---
name: py-scripts-audit
description: "Use when asked to audit, review, validate or measure how much an existing Python scripts collection, CLI tool, batch job or small service (one not created from the template) follows the py-scripts conventions: core/IO separation, timeouts, idempotency, security of shell/deserialization/TLS/paths/secrets, config, logging, exit codes, tests, tooling. Read-only; produces the findings report that py-scripts-rework consumes."
---

# Auditoría de un proyecto Python (scripts y servicios pequeños) contra `py-scripts`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`py-scripts-rework`) lo consume.**

Las reglas viven en `py-scripts`: léela antes (§1 estructura, §3 dominio y aplicación, §4 adaptadores, §5 seguridad, §7 operación). Esta skill **no las repite**: da el método, el catálogo con IDs estables y el formato del informe.

## 1. Inventario (un minuto)

`pyproject.toml`/`requirements*.txt`/`setup.py`/`Pipfile`, versión de Python que declara y la que hay, árbol de ficheros y **líneas por fichero** (`wc -l`), puntos de entrada (`if __name__`, `console_scripts`, `cron`/`systemd`/`Makefile`, servidores `http.server`/Flask/FastAPI), rutas HTTP si hay servicio, `git status` y último commit, `git ls-files` de ficheros `.env*`/`*.pkl`/`*.db`. **Cuenta módulos, líneas y rutas y escribe los totales en el informe.** Estado de partida con lo que el proyecto ya define (tests: `python -m unittest`/`pytest`; lint/tipos solo si hay configuración): crea un entorno **en una copia de `/tmp`** (`uv venv` + `uv pip install -r requirements.txt` o `uv sync`) y anota el resultado tal cual. **No instales nada en el proyecto ni cambies su configuración.**

## 2. Pase mecánico (lo medible se mide)

Usa la herramienta de búsqueda; si el entorno solo deja `grep` por `bash`, agrupa los patrones en un script de `/tmp` creado con la herramienta de escritura de ficheros y ejecútalo (un hook puede bloquear expresiones regulares: pon su variable de desactivación en el **entorno** de la herramienta, no con `export` dentro del texto) y di en el informe cómo lo hiciste. Sin búsqueda, lee los ficheros enteros (un proyecto de scripts cabe) y etiqueta `leído`.

```text
módulos utils|helpers|common|misc, ficheros > 300 líneas                             E1
código que a la vez parsea, decide, hace HTTP/BD/ficheros en una función              E2 (leído)
asignaciones a nivel de módulo: [] {} set() conexiones, os.environ.get, open(, connect(   E3
datetime.now|utcnow|time.time|random.|uuid4 dentro de reglas                          C7
requests.|urlopen|httpx.  sin timeout=                                                C8
traceback|str(e)|repr(e)|format_exc en una respuesta, un log o un payload             A2
.read()  sobre entrada completa / sin límite de filas ni de bytes                     A3
BaseHTTPRequestHandler|Flask|FastAPI|route( sin comprobación de identidad             S1
== con token/secret/password/key ; token en query string (parse_qs)                   S3
.env versionado (git ls-files), secret|token|password|api_key = "literal"            S4
print/log con token, Authorization, filas de datos personales                         S5
shell=True|os.system|os.popen|subprocess con f-string/%/+ de entrada                  S6
pickle.|marshal.|yaml.load( sin SafeLoader|eval(|exec(|shelve                          S7
verify=False|http:// por defecto|ssl._create_unverified_context                       S8
open(  con nombre de fichero de entrada sin normalizar|mktemp(|/tmp/ fijo              S9
CREATE TABLE en tiempo de importación|ejecución                                       D1
execute( con f-string|%|+|.format                                                     D4
print(                                                                                O2
except: pass|except Exception: (sin re-lanzar) ; sys.exit ausente                     O3
os.environ.get|os.getenv disperso con valores por defecto inseguros                   O4
requirements sin versiones, sin lockfile, sin ruff/mypy/CI                            O5
def f(x=[])|def f(x={})  y ausencia de anotaciones de tipo                            E4
```

Si el proyecto ya tiene `scripts/check_architecture.py`, `ruff`, `mypy` o `bandit` configurados, ejecútalos **en la copia**: sus avisos son hallazgos medidos. Que no tengan configuración **no significa que cumpla**: manda el código.

## 3. Pase de criterio: catálogo de hallazgos

Recorre **cada punto de entrada** (script, subcomando, ruta HTTP, tarea programada) preguntando quién puede ejecutarlo, con qué entrada y qué efectos deja (ficheros, red, procesos, BD), y **qué pasa si se ejecuta dos veces o se corta a la mitad** (R1). Cita siempre la regla de `py-scripts` (§).

**Con muchos puntos de entrada (más de ~15) ordénalos por riesgo** (efectos destructivos, red, procesos, entrada de terceros, servicios sin autenticación) y reprodúcelos por orden en una copia de `/tmp` hasta cubrir los de mayor riesgo (al menos 5–10, o todos si hay menos). Los que no mires se listan por nombre en «Qué no comprobé»; «por determinar» no es un resultado dentro de la tabla.

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Módulos `utils/helpers/common/misc`; un fichero/script que lo hace todo (§1) | árbol, `wc -l` | alta |
| E2 | Sin separación entre lógica pura y E/S: parseo, reglas, red y ficheros en la misma función (§3) | leer funciones | alta |
| E3 | Estado global mutable y efectos al importar (conexiones, lectura de entorno, creación de ficheros) (§1, §7) | patrones, `import` del módulo | media |
| E4 | Sin anotaciones de tipo; argumentos por defecto mutables (§1) | patrones | media |
| C6 | Sin puertos: la lógica llama directamente a `requests`, `sqlite3`, `open` (§3) | imports en la lógica | media |
| C7 | Reloj, aleatoriedad o ids no deterministas dentro de reglas (§3) | patrones | media |
| C8 | Llamadas externas sin timeout ni cancelación (§4) | `requests.*` sin `timeout=` | alta |
| R1 | No idempotente: ejecutar dos veces repite el efecto (envío, escritura, cobro); estado escrito sin atomicidad ni bloqueo, un corte lo corrompe (§3, §4) | ejecutar dos veces en la copia; leer la escritura del estado | alta |
| A2 | Excepciones, trazas o rutas internas devueltas al cliente, a un webhook o a un informe (§4, §5) | patrones, provocar un error | media; alta si filtra secretos o SQL |
| A3 | Entrada o salida sin límite: leer todo en memoria, sin máximo de filas/bytes/paginación (§4) | patrones, fichero grande | media |
| S1 | Servicio o endpoint sin autenticación o sin comprobar quién puede ver qué (§5) | por cada ruta: ¿quién? ¿qué datos? | crítica |
| S3 | Token comparado con `==`, sin caducidad, aceptado en la URL; secreto corto o por defecto (§5) | patrones, petición | crítica |
| S4 | Secreto o credencial en el código o en un `.env` versionado (§5) | patrones, `git ls-files` | crítica |
| S5 | Secretos o datos personales en logs, `print`, informes o respuestas (§5) | ejecutar y leer la salida | crítica |
| S6 | Inyección de comandos: `shell=True`, `os.system`, comandos montados con entrada (§5) | patrones, probar con `; touch x` | crítica |
| S7 | Deserialización o evaluación insegura: `pickle`, `yaml.load`, `eval`, `exec` (§5) | patrones | crítica |
| S8 | TLS desactivado (`verify=False`) o `http://` por defecto (§5) | patrones | crítica si lleva credenciales |
| S9 | Ruta controlada por la entrada (path traversal), ficheros temporales inseguros (`mktemp`, `/tmp` fijo) (§5) | patrones, probar con `../` | crítica si escribe |
| D1 | Esquema creado al vuelo (al importar o al arrancar) sin migraciones (§4) | patrones | media |
| D4 | SQL con datos concatenados o formateados (§4, §5) | patrones | crítica |
| O2 | `print` como log, sin niveles ni estructura (§7) | patrones | baja; alta si registra secretos (entonces S5) |
| O3 | Sin códigos de salida (siempre 0), errores tragados (`except: pass`), sin `--dry-run` en operaciones con efectos (§7) | ejecutar un fallo y mirar `$?` | alta |
| O4 | Configuración dispersa sin validar, valores por defecto inseguros (§7) | patrones | media |
| O5 | Sin lockfile ni versiones fijadas, sin ruff/mypy, sin CI ni puerta de arquitectura (§1, §6) | ficheros | media |
| O6 | Sin OpenSpec del contrato (CLI, formatos, códigos de salida) (§8) | `openspec/` | baja |
| T1 | Solo camino feliz: sin tests de fallos, entrada hostil ni idempotencia (§6) | tests existentes | alta |
| T2 | Tests que dependen de red, reloj, ficheros reales o estado global compartido (§6) | leer los tests | media |
| T3 | Sin tests de los límites, errores y códigos de salida (§6) | tests existentes | media |
| X1 | Stack distinto del fijo (`requests`, `pickle`, sin `uv`/tipos) (§Stack) | `requirements`, imports | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy, filtración o pérdida de datos; *alta* = efectos duplicados o dañados, o deja la seguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = un caso de uso o un script, L = transversal o cambia un contrato externo (flags, formatos, payload, códigos de salida).

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando que ejecutaste), **reproducido** (lo ejecutaste y viste el efecto) o **leído**. Una vulnerabilidad (S1–S9, D4) **no se afirma sin reproducirla o sin marcarla `leído`**; `reproducido` exige haberlo ejecutado. Reproduce en **una** copia de `/tmp` con su propio entorno y datos de prueba (BD temporal, un servidor local que haga de webhook, un fichero marcador para la inyección de comandos). Nunca ejecutes los scripts del proyecto contra sistemas reales: sin red externa, con URLs a `127.0.0.1`.

## 5. Informe (formato fijo)

```markdown
# Auditoría Python: <proyecto> (<fecha>, commit <sha>)

## Resumen
Totales: N módulos, N líneas, N puntos de entrada, N rutas.
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: tests/lint/tipos = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `py-scripts-rework`
```

- **Una fila por ID del catálogo**, no una por script ni por ruta: si el mismo ID aparece en varios sitios, una sola fila con todos los `fichero:línea` y todas las reproducciones. Los recuentos cuentan filas.
- **Los recuentos del resumen se cuentan de la tabla, fila a fila, al terminar.** Escribe la tabla primero y el resumen después.
- **`Depende de`:** los `S*`, `D4` y `A2` con secretos se arreglan **en el sitio** y no dependen de `E*`/`C*` (`—`); solo pueden depender de otro `S*`.
- **Ya cumple** no puede estar vacío y **lo que cumple no es un hallazgo**.
- **Decisiones de producto**: cambiar flags, formatos de fichero, payload del webhook, códigos de salida, retirar un endpoint. Nunca las decidas tú.
- **Qué no comprobé:** puntos de entrada no mirados (por nombre), lo que no pudiste ejecutar, sistemas reales (BD, webhook, cron) y el despliegue.
- Un **secreto real versionado está comprometido**: dilo y pide su rotación como acción del propietario.
- Guarda el informe en `docs/py-scripts-audit.md` **solo si te lo piden**; si no, es tu respuesta final.

## 6. Qué NO es hallazgo

Usar `requests` (la librería es legítima: solo faltan `timeout`/`verify`, C8/S8). Usar `http.server`, Flask o FastAPI: stack, solo `X1`. Un `GET /health` público. SQL **parametrizado** donde lo esté. `subprocess.run([...], check=True)` con lista y sin shell. Comparar con `==` un valor que no es secreto (un estado, un nombre). Un `.env.example` sin secretos reales. `print` en un script de una línea cuyo único propósito es imprimir su resultado (la regla es no usarlo como log).

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad |
| Recomendar «reescribir con la plantilla» | Ruta incremental: `py-scripts-rework`. La plantilla es referencia |
| Afirmar una vulnerabilidad sin probar ni marcar `leído` | Reproducir en copia o etiquetar `leído` |
| Etiquetar `reproducido` algo que solo leíste | `reproducido` exige haberlo ejecutado |
| Hallazgos sin `fichero:línea` | Sin ubicación no se puede arreglar |
| Una fila por script o por ruta | Una fila por ID |
| Ejecutar los scripts contra sistemas reales («para ver si funciona») | Solo servidores y BD locales de prueba, en la copia |
| Olvidar la segunda ejecución | Toda operación con efectos se ejecuta dos veces (R1) |
| Mezclar decisiones de producto con hallazgos | Sección propia |
| Contar mal el resumen | Se cuenta de la tabla |
| Modificar el proyecto «de paso» (incluido `.venv`, `__pycache__`, `.db`) | Solo lectura; las pruebas van en `/tmp`; comprueba `git status --ignored` al terminar |
