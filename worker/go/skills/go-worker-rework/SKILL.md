---
name: go-worker-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing Go background worker or scraper toward the go-worker conventions, usually after go-worker-audit: fixing secrets, TLS, SSRF, lost jobs and panics, adding leases, a bounded pool, retries, quotas and graceful shutdown, moving sources behind a port, without breaking the running system."
---

# Refactor de un worker Go hacia `go-worker`

**Estrangulamiento por pasos pequeños. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que compila, pasa `go vet`, tests y lint, y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `go-worker` (las reglas) y parte del informe de `go-worker-audit` (IDs `E C L R S D O T X`). Sin informe, **ejecuta primero la skill `go-worker-audit` completa** (con sus reproducciones): la tabla «antes» de la entrega sale de ahí, no de una lectura rápida. El repo `Tutitoos/open-lintel` (carpeta `worker/go`) es **referencia**: clónalo en `/tmp` y copia un patrón concreto (`queue`, `retry`, el cliente del backend, una fuente) solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/worker`. Sin repositorio o con cambios sin commitear: para y pregunta.
2. Etiqueta el punto de partida: `git tag rework-base`. **Si hay binarios, `.env` o artefactos versionados, ábrelos en su propio commit** (`rework(O3): …`, con `.gitignore`); nunca los mezcles con otro paso. **`go build ./...` no deja binario, pero `go build` sí:** usa `go build -o /dev/null ./...` o `-o bin/` (ignorado), y mira `git status` antes de cada commit. Nunca reescribas la historia para sacar un binario: evítalo.
3. Estado verde de partida: `go build ./... && go vet ./... && go test ./...`. Si ya está rojo, anótalo: no es tuyo, pero no lo empeores.
4. Lista **el contrato con el backend**: endpoints que llama, autenticación aceptada, forma del cuerpo del resultado y semántica de cada llamada. Los endpoints que ya existen se pueden usar aunque el worker no los usara; **inventar uno es cambiar el contrato**.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: `S*`, `L1`, `C6`, `L3` | Lo explotable o lo que pierde trabajo hoy no espera a la arquitectura |
| 2 | **Red de seguridad**: tests de caracterización con `httptest` | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: `.golangci.yml` con `depguard` y trinquete, `Makefile`, CI | Que lo nuevo ya cumpla desde el primer commit |
| 4 | **Rodajas por preocupación**, una por commit (§ abajo) | El grueso: `E*`, `C*`, `R*`, `L*` |
| 5 | **Transversales** independientes: `C2` apagado, `R2` cuota, `D1`, `O1`, `O2`, `E4` | Cada una, un commit |
| 6 | **Cambios de contrato con el backend** (autenticación, forma del resultado, endpoints nuevos) | Solo con aprobación |
| 7 | **Cierre**: nueva auditoría, tests del ciclo de vida, `make lint test` | Medir y documentar |

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada ID: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S1): …`**. **Un commit = un ID**, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. No muevas código para arreglarlo. Estos pasos **cambian comportamiento a propósito**: antes de empezar escribe la lista «qué dejará de funcionar» y entrégala en el resumen.

Cómo se arregla cada uno **sin cambiar el contrato**:
- **S1/S4:** token por cabecera `Authorization` (si el backend la acepta; si no, decisión pendiente), fuera de la URL, del código, de la imagen y de los logs; sin valor por defecto, arrancar sin token es un error. **El token ya estuvo en git: dilo y marca su rotación como acción pendiente del propietario.** No reescribas el historial.
- **S3:** quita `InsecureSkipVerify`. Si de verdad hace falta una CA propia, configúrala; nunca lo desactives.
- **S2:** se conserva el campo `url` del job (es contrato) y se valida su host contra una lista permitida por fuente (configurable). Un host no permitido es un fallo no reintentable.
- **S5/S6:** mensajes sin cuerpo ni URL; `io.LimitReader`.
- **L1:** deja de hacer `ack` permanente; usa el lease que el backend ya ofrece y su `heartbeat`. Declara que ahora un job depende del lease.
- **L3/L5:** comprueba el estado y cierra el cuerpo al entregar el resultado, reintenta lo transitorio, y llama a `fail` cuando el job falla de verdad.
- **C6:** que un parser nunca indexe sin comprobar, y `recover` solo en la frontera de la fuente.

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests con un backend y un proveedor `httptest` que fijan **lo que hace hoy** (qué llama, en qué orden, la forma exacta del cuerpo del resultado). No borres ni reescribas los tests existentes: se sustituyen por otros iguales o más fuertes. Si el heredado depende de globales, aíslalo sin cambiar lo que comprueba. Como no hay costuras, la primera costura es inyectar la URL del backend y el cliente HTTP.

### Paso 3: andamiaje con trinquete

`.golangci.yml` con las reglas `depguard` del esqueleto (ajusta el módulo) y **`issues: new-from-rev: rework-base`**: el código heredado no falla, el nuevo sí. Comprueba que dispara plantando un import prohibido en un paquete **nuevo**.

### Paso 4: rodajas (una por commit)

Una rodaja es **una preocupación** con su test, en este orden:

1. **Dominio y puertos** (`domain`: `Job`, `Result`, `Source`, errores con código). El `main` heredado los usa sin cambiar de comportamiento.
2. **Una fuente** (`sources/<nombre>`): su parser puro con `testdata/` guardado, su cliente con `Timeout` y límite, validación de entrada. El `switch` pasa a registrar fuentes. **Una fuente por commit.**
3. **Cliente del backend** (`internal/backend`): mismas llamadas y mismo cuerpo; errores sin URL.
4. **Cola, pool, reintentos y scheduler** con lease, cancelación y apagado; el `main` pasa a ser la raíz de composición.
5. Borra el código viejo de esa rodaja cuando nada lo use. `main.go` queda como composición.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **un solo paquete nuevo** (o una fuente) más sus tests. Si aparecen dos paquetes nuevos distintos, divídelo.

### Paso 6: contrato con el backend

Proponer transición, no sustitución. **Contrato:** autenticación aceptada, endpoints, forma del resultado, códigos que el backend espera. No cambies ninguno por decisión propia. Si el backend no ofrece una llamada que necesitas (lease, cancelación, `fail`), anótalo como decisión pendiente y sigue con lo que no depende de ella.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → go build/vet/test -race + lint → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de un hallazgo ni de una rodaja. Si no se puede dejar verde, **vuelve atrás** (`git reset --hard`) y explica por qué.

**Cada commit debe estar en verde en un clon limpio**, no solo en tu máquina.

**Autoverificación antes de entregar**, en una copia (`cp -R`), commit por commit:
`for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && go build ./... && go vet ./... && go test -race -count=1 ./... || echo "ROJO $c"; done`. Un commit en rojo es un fallo de la entrega. Compara también las llamadas al backend antes y después (orden, rutas, cuerpo): deben coincidir salvo lo aprobado y lo declarado.

## 3. Cuándo parar y preguntar

Pregunta (o, si ejecutas sin interacción, **no hagas el cambio**, anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: cambiar la autenticación más allá de moverla a la cabecera aceptada, la forma del cuerpo del resultado, endpoints o sus códigos; añadir un endpoint al backend; cambiar de broker o de modelo de ejecución.

## 4. Entrega

**Obligatorio: nueva auditoría** (la skill `go-worker-audit` completa sobre el estado final) y la tabla de recuentos por severidad **antes → después**. Sin esa tabla no hay entrega. Un hallazgo cuyo arreglo no pudiste ejecutar (la imagen Docker no construida, un CI no lanzado) se cuenta como **sin verificar**, no como resuelto.

Resumen con: pasos hechos (ID ⇒ commit), **cambios de comportamiento** (lista), decisiones pendientes, **acciones que solo puede hacer el propietario** (rotar el token), la tabla antes/después, qué no se hizo. Sin «todo adaptado» si quedan pendientes.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Reescribo con el esqueleto, es más rápido» | Pierde comportamiento y tests y no deja puntos de retorno. Pasos pequeños |
| «Primero la arquitectura, luego la seguridad» | Lo explotable o lo que pierde trabajo se arregla primero, en el sitio |
| «Quito el `ack` y listo» | Cambia quién es dueño del job: necesita lease y heartbeat en el mismo paso, y declararlo |
| «Pongo `Fail` si el backend no responde» | Abandona: el lease decide, no tú |
| «Añado un endpoint de cancelación al backend» | Inventar un endpoint es cambiar el contrato. Usa los que existen o anota la decisión |
| «El token ya lo cambié en el código, está arreglado» | Está en el historial: se rota. Acción del propietario, nunca un hecho tuyo |
| «Subo los reintentos a 10 para ir seguro» | Los permanentes fallan al primer intento; los transitorios con tope y backoff |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
| «Pasa en mi máquina» | Build, vet, tests `-race` y lint tras **cada** paso y en un clon limpio |
