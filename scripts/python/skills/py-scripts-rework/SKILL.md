---
name: py-scripts-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing Python scripts collection, CLI tool, batch job or small service toward the py-scripts conventions, usually after py-scripts-audit: separating pure logic from IO, adding timeouts and idempotency, fixing injection/deserialization/TLS/secrets findings, adding exit codes, config validation, typing, tests and tooling, without breaking what runs today."
---

# Refactor de un proyecto Python hacia `py-scripts`

**Estrangulamiento por rodajas. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que pasa los tests (y ruff/mypy en lo nuevo) y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `py-scripts` (las reglas) y parte del informe de `py-scripts-audit` (IDs `E C S D O R T X`). Sin informe, **ejecuta primero la skill `py-scripts-audit` completa** (con sus reproducciones): la tabla «antes» de la entrega sale de ahí. El repo `Tutitoos/open-lintel` (carpeta `scripts/python`) es **referencia**: clónalo en `/tmp` y copia un patrón concreto (el puerto, el estado atómico, la configuración, la puerta de arquitectura) solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/py-scripts`. Sin repositorio o con cambios sin commitear: para y pregunta. Si el entorno bloquea `git checkout`, usa `git worktree add`.
2. Etiqueta el punto de partida: `git tag rework-base`. **Si hay `.venv`, `__pycache__`, `*.db`, `*.pkl`, `.env` versionados, ábrelos en su propio commit** (`rework(O5): …`, con `.gitignore`); nunca los mezcles con otro paso.
3. Entorno reproducible **fuera del proyecto o ignorado** (`uv venv`, `uv pip install`); estado de partida con los tests que ya existan. Si ya está rojo, anótalo: no es tuyo, pero no lo empeores.
4. Lista **qué comportamiento externo existe**: flags y argumentos, variables de entorno, formatos de fichero de entrada y salida, forma del payload que se envía, rutas HTTP, códigos de salida, nombres de ficheros de estado. Es el contrato que no se rompe sin permiso.
5. **Nunca ejecutes los scripts contra sistemas reales** mientras trabajas: webhook, BD y ficheros son locales y de prueba.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: `S*`, `D4`, y `A2` si filtra secretos | Lo explotable hoy no espera a la estructura |
| 2 | **Red de seguridad**: tests de caracterización del script/endpoint | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: `pyproject.toml`, `uv.lock`, ruff, mypy (solo en lo nuevo), puerta de arquitectura, CI | Que lo nuevo cumpla desde el primer commit |
| 4 | **Rodajas**: un script o caso de uso por commit: núcleo puro + puertos + adaptadores + composición | El grueso: `E*`, `C*` |
| 5 | **Transversales**: `R1` idempotencia y estado atómico, `C8` timeouts y reintentos acotados, `A3` límites, `O3` códigos de salida y `--dry-run`, `O4` configuración validada, `O2` logging | Cada una, un commit |
| 6 | **Cambios de contrato externo** (flags, formatos, payload, códigos de salida) | Solo con aprobación y con transición |
| 7 | **Cambios de stack** (`X1`: `requests`→`httpx`, `pickle`→JSON, sqlite→otra BD) | Último y aparte, con plan de datos |
| 8 | **Cierre**: nueva auditoría, specs OpenSpec del contrato que se conserva, verificación completa | Medir y documentar |

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*`/`D4`: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S6): …`**. **Un commit = un ID**, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. Qué suele pedir cada uno: `S6` lista de argumentos sin shell (`subprocess.run([...], check=True)`) o `shutil`/`zipfile` de la librería estándar; `S7` JSON (o `yaml.safe_load`) en lugar de `pickle`/`yaml.load`, y una comparación explícita en lugar de `eval`; `S8` quitar `verify=False` y exigir `https://`; `S9` resolver la ruta y comprobar que queda dentro del directorio de salida, y `tempfile.mkstemp`/`NamedTemporaryFile`; `D4` parámetros `?`; `S3` `hmac.compare_digest`, cabecera `Authorization` en lugar de la URL; `S4`/`S5` secreto fuera del código y del repo (`.env.example`), y logs sin tokens ni filas de datos. **Cambian comportamiento a propósito**: antes de empezar, escribe la lista «qué dejará de funcionar» y entrégala en el resumen. Si un arreglo invalida datos que ya existen (un token en la URL que usan clientes), implementa la lectura compatible durante una transición o déjalo como decisión pendiente; nunca rompas lo que corre sin decirlo. **`pickle` es exactamente el caso en que NO hay lectura compatible:** cargar un `pickle` ya es ejecutar su contenido. `S7` se cierra de verdad solo cuando desaparece `pickle.load`: el estado pasa a JSON, y el fichero antiguo se ignora y se informa (la ejecución siguiente puede repetir un envío una vez) o lo migra una acción manual y explícita del propietario. «Dejé pickle pero con datos simples» o «con un `Unpickler` restringido» no cierra el hallazgo: se cuenta como abierto.

Un **secreto que estuvo en git está comprometido**: quítalo del código y de lo versionado (`.gitignore`, `.env.example`) y deja **la rotación como acción pendiente del propietario**; no reescribas el historial.

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests que fijan **lo que hace hoy** (salida, ficheros escritos, payload que se enviaría a un servidor local de prueba, códigos de estado, **código de salida**), con aislamiento propio (directorio temporal, BD temporal, servidor local en un hilo). No borres ni reescribas los tests existentes; solo los sustituyes por otros iguales o más fuertes. **Cambiar el cableado de un test para inyectar dependencias (la línea que construye el objeto) no es reescribirlo**: se hace sin pedir permiso siempre que las aserciones no cambien. Si el script solo se puede probar ejecutándolo entero, la primera costura es una función `main(argv)` que devuelve el código de salida, separada de `if __name__ == "__main__"`.

### Paso 3: andamiaje

`pyproject.toml` con `requires-python`, dependencias con versión y `uv.lock` (**el lockfile va en el mismo commit que cualquier cambio de dependencias**: un commit con `pyproject.toml` nuevo y sin `uv.lock` actualizado falla `uv sync --locked` y cuenta como commit en rojo); `ruff` y `mypy` configurados con trinquete: reglas estrictas para el código **nuevo** (`per-file-ignores` o `exclude` decreciente para el heredado, lista que cada rodaja migrada reduce); copia `scripts/check_architecture.py` del esqueleto (stdlib `ast`, sin dependencias) con el legado como excepción explícita y decreciente. **Comprueba que dispara plantando una violación en un módulo nuevo.** Un `Makefile` o scripts con `verify` y un workflow de CI.

### Paso 4: una rodaja

Elige un script o caso de uso (primero el más simple, y el que tenga más riesgo si ya está cubierto por tests). En este orden, cada pieza con su test:

1. `domain/`: tipos inmutables, errores, la regla pura (sin E/S, sin reloj, sin aleatoriedad; el dinero en enteros) y el puerto como `typing.Protocol` (§3).
2. `app/`: el caso de uso que orquesta puertos (`run(source, sink, state, clock, dry_run)`), idempotente.
3. `adapters/`: **mantén la librería actual** (si es `requests` o `sqlite3`, implementa el puerto con ella). Cambiarla es el paso 7.
4. Composición en `bootstrap.py` y el punto de entrada pasa a ser un `cli.py` fino que devuelve códigos de salida.
5. **El script antiguo se convierte en un envoltorio fino** (mismos flags, misma salida) que llama a lo nuevo. Pasan los tests del paso 2.
6. Borra el código viejo de esa rodaja cuando nada lo use. `utils.py`/`helpers.py` desaparecen cuando migra **la última** rodaja que los usaba.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **un solo caso de uso** (un script) más sus adaptadores y tests. Si aparecen dos, divídelo. Mover todo a capas «de golpe» es la reescritura por la puerta de atrás. **Los transversales del paso 5 también son un commit por ID** (`R1`, `O3`, `A3` por separado) aunque toquen el mismo fichero: se secuencian, cada uno con su test, no se juntan.

### Paso 5: transversales

`R1`: clave de ejecución + estado escrito de forma **atómica** (fichero temporal en el mismo directorio, `fsync`, `os.replace`) y bloqueo contra ejecuciones simultáneas; el efecto no se repite si se vuelve a ejecutar con la misma entrada. `C8`: timeouts de conexión y lectura explícitos, reintentos acotados solo ante 5xx y timeouts. `O3`: salida 0/1/2 documentada, errores no tragados, `--dry-run` sin efectos. `O4`: configuración validada al arrancar que **falla cerrada**. Cada una, un commit y su test.

### Pasos 6 y 7: contrato y stack

Proponer transición, no sustitución. **Flags, formatos de fichero, forma del payload, códigos de salida y mensajes que alguien parsea son contrato**: cambiar «siempre 0» por códigos reales (`O3`) cambia lo que ve un cron o un CI, así que es decisión pendiente salvo que un `S*` lo exija. Convierte un estado `pickle` leyendo ambos formatos durante una versión. No elimines un flag ni un endpoint por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → tests + ruff + mypy (en lo nuevo) + puerta de arquitectura → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** y explica por qué.

**Cada commit debe estar en verde en un clon limpio** (entorno nuevo con `uv sync --locked`). **Comprobación obligatoria antes de entregar:** recorre todos los commits y entrega la lista; si alguno está en rojo, **arréglalo reconstruyendo la rama** (`git rebase -i`/`--exec` sobre tu rama de trabajo, que no es historia compartida), no lo dejes «corregido en el siguiente commit». **Reescribir tu propia rama de trabajo no requiere permiso** (no es historia compartida): hazlo; no entregues un commit rojo «pendiente de tu visto bueno».

**Autoverificación antes de entregar**, en una copia o worktree, commit por commit: `for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && <instalar> && <tests> || echo "ROJO $c"; done`. Un commit en rojo es un fallo de la entrega. Compara también la superficie externa antes y después (flags, rutas, formato de salida): debe coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, si ejecutas sin interacción, **no hagas el cambio**, anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: cambiar un flag, un formato de fichero o de payload, un código de salida o una ruta; retirar un endpoint; migrar datos existentes; cambiar de librería o de motor de BD.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (la skill `py-scripts-audit` completa sobre el estado final, no un vistazo; no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) y la tabla de recuentos por severidad **antes → después**. Un hallazgo cuyo arreglo no pudiste ejecutar se cuenta como **sin verificar**, no como resuelto.

**Si no llegaste a ejecutar la auditoría completa, la entrega no está terminada**: dilo en la primera línea del resumen.

Resumen con: pasos hechos (ID ⇒ commit), **cambios de comportamiento** (lista), decisiones pendientes, **acciones que solo puede hacer el propietario** (rotar secretos), la tabla antes/después, qué no se hizo. Sin «todo adaptado» si quedan pendientes.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido copiar la plantilla y borrar lo heredado» | Pierde comportamiento y tests, y no deja puntos de retorno. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual |
| «Cambio `requests` por `httpx` y `pickle` por JSON de paso» | Es el paso 7 (salvo `S7`, que es el paso 1 con lectura compatible) |
| «Hay que tipar y reestructurar antes de arreglar la seguridad» | Lo explotable se arregla primero, en el sitio |
| «Pongo códigos de salida correctos de paso» | Es contrato: decisión pendiente |
| «`shell=True` está bien porque el argumento es mío» | La entrada llega de un flag, un fichero o un pedido: `S6` |
| «El `.env` ya no está en el código, está arreglado» | Está en el historial: se rota. Acción del propietario |
| «Las capas de golpe en un commit y luego pulo» | `git show --stat` con varios casos de uso se divide |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
| «Pasa en mi máquina» | Tests tras cada paso y en un clon limpio con `uv sync --locked` |
