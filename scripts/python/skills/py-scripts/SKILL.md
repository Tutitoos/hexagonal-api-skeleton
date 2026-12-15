---
name: py-scripts
description: "Use when creating, extending or reviewing Python scripts, batch jobs, CLI tools or small HTTP services (new project, new subcommand, new input/output adapter, webhook or API call, state or lock file, config and secrets, logging, exit codes, a small FastAPI service, tests, tooling, architecture gate) that must keep pure logic apart from IO, be idempotent and fail closed, with uv, ruff, mypy --strict, pytest, pydantic-settings and httpx."
---

# Python scripts y servicios pequeños (`py-scripts`)

Convención del equipo para scripts, jobs por lotes, CLIs y servicios HTTP pequeños en Python. No es hexagonal pesado: es la versión mínima que mantiene un script **testeable, idempotente y seguro**: núcleo puro, puertos, adaptadores, una raíz de composición. Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `scripts/python` (paquete `digest`: un resumen de pedidos CSV/JSON entregado una vez a stdout o a un webhook, más un servicio FastAPI opcional). Esta skill vive en ese repo (`scripts/python/skills/py-scripts/SKILL.md`). Para leer los patrones, clónalo: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/scripts/python`.

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/scripts/python <nombre>`, `rm -rf skills testdata examples`, `git init`, renombrar el paquete `digest` y el dominio, y verificar con `make verify`. Borra lo que no uses (§2).
**Código nuevo en un proyecto existente:** lee primero el patrón equivalente del esqueleto y repítelo. Si el repo ya tiene su propio patrón, manda el del repo.
**Proyecto existente que no sigue esto (scripts heredados):** `py-scripts-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `py-scripts-rework` lo adapta por rodajas, sin reescribir. Nunca copies el esqueleto encima de un proyecto vivo. Si `skill://py-scripts-audit` o `skill://py-scripts-rework` no resuelven, léelas por ruta: `~/.omp/agent/skills/py-scripts-<audit|rework>/SKILL.md`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** Python ≥ 3.14 · `uv` (`uv.lock` commiteado, `uv sync --locked`) · layout `src/` · `ruff` (lint y formato, con las reglas de seguridad `S`) · `mypy --strict` · `pytest` · `pydantic` + `pydantic-settings` (frontera y configuración) · `httpx` (nunca `requests`) · `argparse`, `logging`, `csv`, `json` de la librería estándar · servicio opcional: `fastapi` + `uvicorn` (extra `service`).
**Tests (obligatorio):** todo cambio es **test primero** y no está terminado sin `make verify` en verde (instalación bloqueada, ruff, formato, mypy, puerta de arquitectura, pytest). Un test que no puede fallar (cableado, tautologías, «no lanza») no cuenta.
**Principio:** la lógica no sabe de dónde vienen los datos ni a dónde van. Lo hace cumplir `scripts/check_architecture.py` (solo `ast`, sin dependencias) con un test por regla; si falla, la estructura está mal, no la puerta.

## 1. Estructura

```
pyproject.toml  uv.lock  Makefile  Dockerfile  .env.example  README.md
src/<paquete>/
  domain/        PURO: tipos inmutables, errores, reglas, puertos (typing.Protocol). Solo librería estándar
  app/           casos de uso: orquestan puertos. Importa solo domain
  adapters/      E/S: lectores de entrada, estado en fichero, cliente HTTP, salida. Aquí viven httpx, csv, os, fcntl
  service/       (opcional) FastAPI fino: llama solo a app
  config.py      Settings (pydantic-settings, PREFIJO_*), falla cerrado
  logging.py     JSON a stderr, con redacción de credenciales
  bootstrap.py   raíz de composición: ÚNICO módulo que lee el entorno y construye adaptadores
  cli.py         ÚNICO módulo que imprime; devuelve códigos de salida
scripts/check_architecture.py   tests/   openspec/   examples/
```

Prohibido: módulos o carpetas `utils/ helpers/ common/ misc/ models/ controllers/`, y ficheros-dios de cientos de líneas. Imports **absolutos** (ruff prohíbe los relativos). `service` es singular: es el adaptador HTTP, no una capa «services».

## 2. Qué es obligatorio y qué depende

**Obligatorio siempre:** capas y dirección de dependencias, puertos, configuración validada que falla cerrada, códigos de salida, timeouts, idempotencia en todo lo que deja un efecto, logs a stderr sin secretos, tests de la capa que tocas, `make verify` en verde.

| Pieza | Solo si… |
|---|---|
| `service/` + FastAPI | hay que exponer algo por HTTP. Un script puro no lo necesita: bórralo con su extra y su ruta en la config |
| Estado en fichero (`RunState`) | hay un efecto que no debe repetirse (envío, cobro, escritura externa). Un script de solo lectura o transformación no lo necesita |
| Webhook/HTTP saliente | el resultado debe llegar a otro sistema |
| Reintentos | la operación es idempotente de verdad (clave de idempotencia enviada) |
| OpenSpec | el contrato (flags, formatos, payload, códigos de salida, rutas) lo consume alguien más (§8) |
| Dockerfile | se despliega como servicio |

## 3. Dominio y aplicación

- **`domain`: solo librería estándar.** Nada de pydantic, httpx, fastapi, `os`, `pathlib` con E/S, `subprocess`. Tipos `@dataclass(frozen=True, slots=True)`, errores propios con un `code` estable, funciones puras.
- **Dinero en enteros** (céntimos) más código de moneda; nunca `float`. Identificadores y fechas se construyen fuera o llegan por puertos.
- **Tiempo, aleatoriedad e ids se inyectan** (`Clock`, generador de ids). Prohibido `datetime.now()`, `time.time()`, `random`, `uuid4()` en `domain` y `app` (la puerta lo escanea). Usa siempre fechas con zona (UTC).
- **Puertos = `typing.Protocol`** en `domain` (`OrderSource`, `DigestSink`, `RunState`, `Clock`): la lógica los recibe, no los importa.
- **`app`: casos de uso** (`run_digest(source, sink, state, clock)`, `preview_digest`, `summarize_orders`). Importan solo `domain`. Idempotencia: una **clave de ejecución** (hash del contenido de la entrada + fecha) se registra en el estado **solo después de que el destino aceptó**; si ya está, la ejecución se salta. El **dry-run** (`check`, `run --dry-run`) no toma el bloqueo, no escribe estado ni llama a un destino y no exige credenciales.
- La entrada se valida **fila a fila**: una fila mala se informa por número y motivo, nunca por valor; `--strict` convierte cualquier rechazo en un código de salida distinto.

## 4. Adaptadores

- **Fuentes:** acotadas (bytes máximos y filas máximas), CSV en streaming, filas malformadas informadas en vez de abortar.
- **Estado en fichero:** escritura **atómica** (fichero temporal en el mismo directorio, `fsync`, `os.replace`), **bloqueo** contra ejecuciones simultáneas (`fcntl.flock`; una segunda ejecución se rechaza), directorio de estado que existe y no es escribible por todos, formato JSON (nunca `pickle`).
- **Cliente HTTP (`httpx`):** timeouts de conexión y de lectura **explícitos**; reintentos acotados solo ante 5xx y timeouts y con la **misma clave de idempotencia**; **sin seguir redirecciones**; HTTPS obligatorio salvo opt-in explícito y con nombre inequívoco (`..._ALLOW_INSECURE`); el token viaja **solo** en la cabecera `Authorization`; los errores llevan un código, **nunca la URL, cabeceras ni cuerpo**. Jamás `verify=False`.
- **SQL (si lo hay):** parámetros (`?`), esquema por migraciones, nunca al importar.
- **Procesos externos:** `subprocess.run([lista], check=True, timeout=…)`, sin shell, sin construir comandos con entrada. Si la librería estándar lo hace (`shutil`, `zipfile`), usa esa.
- **Ficheros de salida:** la ruta final se resuelve y se comprueba que queda dentro del directorio previsto; temporales con `tempfile.mkstemp`/`NamedTemporaryFile`.
- **Servicio (`service/`):** autenticación por `Authorization: Bearer` con `hmac.compare_digest`; el token (≥ 32 caracteres) viene del entorno y el arranque **falla** sin él; **tamaño máximo de cuerpo**; respuestas de error `{"error": {"code": …}}` con códigos estables y sin trazas; sin documentación publicada por defecto; `GET /health` público y mínimo. La política de qué puede ver quién se decide en la capa que corresponde, nunca «cualquiera que llegue».

## 5. Seguridad (lo que más se rompe en scripts)

| Regla | Detalle |
|---|---|
| Sin secretos en el repo ni en el código | Todo por variable de entorno (`PREFIJO_*`); `.env` en `.gitignore`; `.env.example` sin valores reales y con los comentarios en su propia línea |
| Sin secretos ni datos personales en logs, `print`, informes o respuestas | `logging.py` redacta cualquier clave que parezca token/secret/password/authorization |
| Sin `shell=True`, `os.system`, `eval`, `exec`, `pickle`, `yaml.load` | Lista de argumentos, JSON, `yaml.safe_load`; la puerta lo prohíbe en `src` |
| TLS siempre verificado | `http://` solo con opt-in explícito |
| Rutas controladas por la entrada | Resolver y comprobar el directorio; nunca concatenar un nombre recibido |
| Comparaciones de secretos | `hmac.compare_digest`; el token nunca en la URL |
| Errores hacia fuera | Un código estable; el detalle va al log (sin secretos), no al cliente ni al webhook |
| Dependencias | Versiones fijadas por `uv.lock`; ruff con las reglas `S` activas |

## 6. Tests

| Capa | Cómo |
|---|---|
| Dominio | tablas puras: aritmética de dinero, motivos de rechazo, totales por moneda, orden determinista |
| Casos de uso | fakes de los puertos (`tests/fakes.py`): idempotencia (misma entrada dos veces ⇒ un envío), un fallo del destino **no** registra estado, dry-run sin efectos, filas inválidas parciales |
| Adaptadores de entrada | límites de bytes y filas, filas malformadas informadas, formato incorrecto |
| Estado | un corte entre escribir y reemplazar deja intacto el fichero anterior; una segunda ejecución simultánea se rechaza |
| Webhook | `httpx.MockTransport`: timeouts configurados, reintentos solo ante 5xx/timeout y acotados, no sigue redirecciones, exige HTTPS, el token nunca aparece en logs ni excepciones |
| Servicio | autenticación obligatoria, 401/413/422, sin trazas, `/health` público, forma de la respuesta |
| Configuración | matriz de «falla cerrada» (secretos cortos, URL insegura, directorio de estado inseguro); los errores no imprimen secretos |
| CLI | un test por código de salida, stdout parseable, logs solo en stderr, `--dry-run` sin escrituras |
| Logging | redacción |
| Puerta de arquitectura | violaciones plantadas por regla, y un meta-test que prueba que cada regla dispara |
| Integración | `python -m <paquete>` real contra un servidor HTTP local que hace de webhook |

**Cómo se trabaja:** primero el test que falla por la razón correcta; un bug se arregla con un test que lo reproduce. Tests deterministas, sin red externa, sin reloj real, con `tmp_path`. `filterwarnings = error`. Dobles solo en los puertos.

## 7. Operación

- **Códigos de salida documentados** (`0` ok o saltado, `1` fallo de ejecución, `2` uso o configuración, `3` entrada rechazada con `--strict`). Un script que siempre devuelve 0 miente a su cron.
- **Salida:** exactamente un documento JSON en stdout por invocación (resultado máquina-legible); los logs, una línea JSON por evento, **solo en stderr**.
- **Configuración:** una clase `Settings` (pydantic-settings, prefijo propio) que falla cerrada **al arrancar**; valores por defecto seguros; `bootstrap.py` es el único que la lee. Nada de `os.environ.get` suelto, nada de efectos al importar.
- **Idempotente y reintentable:** ejecutar dos veces con la misma entrada no repite el efecto; un corte a la mitad no corrompe el estado.
- **Límites conocidos** (`shortcut: <límite>, <cuándo mejorar>`) como comentario junto al código y en «Known limits» del README.

## 8. Contrato y comprobaciones

`openspec/specs/<capacidad>/spec.md` describe comportamiento observable (flags, formatos, códigos de salida, rutas y errores del servicio, configuración), nunca módulos. Flujo: delta en `openspec/changes/` → `npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive` en verde → implementar con test primero → archivar. Cualquier cambio de flag, formato, payload o código de salida es un cambio de contrato: va con su delta.

**Checklist de un cambio:** 1. test que falla · 2. dominio (regla pura + tipo) · 3. puerto si hay E/S nueva · 4. caso de uso · 5. adaptador (con límites, timeouts, errores sin detalle) · 6. composición en `bootstrap.py` y flag en `cli.py` · 7. configuración nueva en `Settings` + `.env.example` (hay un test que las mantiene sincronizadas) · 8. delta OpenSpec si cambia el contrato · 9. `make verify`.

## 9. Errores frecuentes

| Error | Corrección |
|---|---|
| Un único `script.py` que parsea, decide, llama a la red y escribe ficheros | Núcleo puro + puertos + adaptadores |
| `utils.py`/`helpers.py` | Cada función a su capa con nombre de dominio |
| Lógica que importa `requests`/`sqlite3`/`open` | Puerto en `domain`, adaptador en `adapters` |
| `datetime.now()`/`random` dentro de una regla | `Clock` o id inyectados |
| `requests.post(...)` sin `timeout=` | `httpx` con timeouts explícitos |
| `verify=False`, URL `http://` por defecto | TLS verificado; HTTPS obligatorio |
| `shell=True`, `os.system`, comando con f-string | Lista de argumentos o librería estándar |
| `pickle`, `yaml.load`, `eval` | JSON, `yaml.safe_load`, comparación explícita |
| Token en la URL o comparado con `==` | Cabecera `Authorization` y `hmac.compare_digest` |
| `.env` o secreto por defecto en el código | Entorno obligatorio; falla cerrada |
| `print(f"token={token}")`, filas de clientes en logs | Logger con redacción; ni datos personales ni secretos |
| `except: pass`, devolver siempre 0 | Errores tipados y códigos de salida |
| Devolver `str(e)`/traza al cliente o al webhook | Código estable; detalle al log |
| Escribir el estado en sitio, sin bloqueo | Temporal + `os.replace` + `flock` |
| Reintentar sin clave de idempotencia | Misma clave en cada reintento |
| Registrar el estado antes de que el destino acepte | Solo después de la aceptación |
| Leer toda la entrada en memoria sin límite | Streaming con máximos de bytes y filas |
| Ruta de salida construida con el nombre recibido | Resolver y comprobar el directorio |
| Mutables por defecto (`def f(x=[])`) y sin anotaciones | Tipos estrictos; `None` y construir dentro |
| Dinero como `float` | Enteros en céntimos |
| Cambiar un flag o el formato «de paso» | Es contrato: delta OpenSpec y aprobación |

## 10. Gotchas verificados

Ver «Gotchas» del `README.md` de `scripts/python` (paquete y módulo `logging`, `httpx2` solo en desarrollo, comentarios en `.env`, extra `service`, clave de ejecución por fecha UTC, imagen sin instalación editable).

## Fuentes

Los gemelos del mismo repo (`api/go`, `api/ts`, `api/rust`, `worker/go`): mismas ideas (falla cerrada, puerta de arquitectura con violaciones plantadas, clave de idempotencia, errores con código estable) aplicadas a un script.
