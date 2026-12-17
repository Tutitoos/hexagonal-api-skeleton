---
name: go-hexagonal-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing Go API toward the go-hexagonal-api conventions, usually after go-hexagonal-audit: moving controllers/services/models code into domain, application and platform layers, adding CQRS buses, moving authorization into handlers, fixing security findings, without breaking the running system."
---

# Refactor de un proyecto Go hacia `go-hexagonal-api`

**Estrangulamiento por rodajas verticales. Nunca reescritura ni copiar la plantilla encima. Cada paso es un commit que compila, pasa `go vet`, tests y lint, y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `go-hexagonal-api` (las reglas) y parte del informe de `go-hexagonal-audit` (IDs `E C A S D O T X`). Sin informe, haz primero la auditoría. El repo `Tutitoos/open-lintel` (carpeta `api/go`) es **referencia**: clónalo en `/tmp` y copia un patrón concreto (`kit/`, `errcode`, un handler) solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/hexagonal`. Sin repositorio o con cambios sin commitear: para y pregunta.
2. Etiqueta el punto de partida: `git tag rework-base`.
3. Estado verde de partida: `go build ./... && go vet ./... && go test ./...`. Si ya está rojo, anótalo: no es tuyo, pero no lo empeores.
4. Lista **qué comportamiento externo existe** (rutas, formas JSON, códigos de estado, tokens). Es el contrato que no se rompe sin permiso.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: hallazgos `S*` y `A4`, `D4` | Lo explotable hoy no espera a la arquitectura |
| 2 | **Red de seguridad**: tests de caracterización de la rodaja | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: lint con trinquete, `Makefile`, CI, `kit/`, `errcode` | Que lo nuevo ya cumpla desde el primer commit |
| 4 | **Rodajas verticales**, una por caso de uso | El grueso: `C*`, `E*` |
| 5 | **Transversales** independientes: `A2` errores, `A3` paginación, `D2` N+1, `D3` índices, `D5` pool dentro de su transacción (test con `MaxConns=1` en rojo antes; el arreglo es pasar `tx`), `C8` contexto, `C7` reloj, `O*` | Cada una, un commit |
| 6 | **Cambios de contrato externo** (`A1` REST→GraphQL, ids, login) | Solo con aprobación y con transición |
| 7 | **Cambios de stack** (`X1`): ORM, motor de BD | Último y aparte, con plan de datos |
| 8 | **Cierre**: nueva auditoría, specs OpenSpec del comportamiento que se conserva, `make lint test specs` | Medir y documentar |

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*`: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S1): …`**. **Un commit = un ID**: S1, S2, S3… son commits distintos, aunque toquen el mismo fichero. No muevas código para arreglarlo. Estos pasos **cambian comportamiento a propósito**: antes de empezar, escribe la lista «qué dejará de funcionar» (por ejemplo «un cliente ya no podrá borrar tickets ajenos») y dásela al usuario en el resumen. Si un arreglo exige migrar datos (contraseñas en claro ⇒ hash), implementa la verificación compatible (comprobar hash y, si no lo es, comparar y re-guardar con hash al iniciar sesión) o deja la migración como decisión pendiente. Nunca bloquees a usuarios existentes sin decirlo.

**S3 con tokens emitidos por otro sistema** (otro servicio, el backend Node que se está sustituyendo): endurecer la verificación (`exp`, `iss`, `aud`, `sub` obligatorios, algoritmo fijado) invalida los tokens que ese emisor ya firma sin esos claims. Antes del arreglo, inspecciona un token real del emisor (decodifica el payload) y escribe qué claims trae; exige solo los que trae hoy, y lista el resto («el emisor no pone `aud`») como acción del propietario del emisor o decisión pendiente. Nunca rompas el login de los clientes existentes por cumplir la regla.

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests a nivel HTTP por las rutas actuales que fijan **lo que hace hoy** (códigos de estado, JSON, reglas), con aislamiento propio. No borres ni reescribas los tests existentes; solo los sustituyes por otros iguales o más fuertes. Si el heredado falla por estado global, aíslalo sin cambiar lo que comprueba.

### Paso 3: andamiaje con trinquete

`.golangci.yml` con las reglas `depguard` de la plantilla (ajusta el módulo) y **`issues: new-from-rev: rework-base`**: el código heredado no falla, el código nuevo sí. Así la migración solo avanza. Comprueba que dispara plantando un import prohibido en un paquete **nuevo**.

### Paso 4: una rodaja vertical

Elige un caso de uso (primero el más simple de escritura y el más simple de lectura). En este orden, cada pieza con su test:

1. Dominio: value objects, agregado, errores sentinel, puerto (§3).
2. Aplicación: command/query + handler que empieza con `auth.Require` y la política (§4), un paquete en gerundio.
3. Adaptador de almacenamiento: **mantén la librería actual** (si es gorm, implementa el puerto con gorm). Cambiarla es el paso 7.
4. Registro en los buses.
5. **El handler HTTP antiguo se convierte en un adaptador fino que llama al bus.** Rutas y JSON idénticos: el contrato externo no se mueve. Pasan los tests del paso 2.
6. Borra el código viejo de esa rodaja cuando nada lo use. Las capas heredadas (`controllers/`, `services/`, `models/`…) desaparecen cuando migra **la última** rodaja que las usaba, no antes.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **un solo paquete de aplicación** (un caso de uso) más sus adaptadores y tests. Si aparecen dos paquetes en gerundio distintos, divídelo. Hacer varias rodajas «juntas porque son parecidas» es la reescritura por la puerta de atrás.

### Pasos 6 y 7: contrato y stack

Proponer transición, no sustitución. **Códigos de estado, formas de JSON y mensajes de error son contrato**: arreglos como pasar un 500 a 400/404/409 (`A2`) cambian lo que ven los clientes, así que son decisión pendiente salvo que un `S*` los exija. Por ejemplo, mantener los handlers REST como adaptadores sobre los buses y **añadir** GraphQL al lado; retirar REST cuando los consumidores migren. No elimines un endpoint, un login o una forma de ID por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → go build/vet/test + lint → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** (`git reset --hard` al último commit) y explica por qué.

**Autoverificación antes de entregar**, en una copia (`cp -R`), commit por commit:
`for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && go build ./... && go vet ./... && go test -count=1 ./... || echo "ROJO $c"; done`. Un commit en rojo es un fallo de la entrega. Compara también las rutas HTTP antes y después (`git show rework-base:<fichero de rutas>`): deben coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, si no puedes preguntar porque ejecutas sin interacción, **no hagas el cambio**, anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: retirar o cambiar una ruta, un JSON, un código de estado, un login o un tipo de ID; cambiar la política de autorización más allá de lo que fija un `S*`; migrar datos; cambiar de ORM o de BD.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) (la skill `go-hexagonal-audit` completa sobre el estado final, no un vistazo) y la tabla de recuentos por severidad **antes → después**. Sin esa tabla no hay entrega.

Resumen con: pasos hechos (ID ⇒ commit), **cambios de comportamiento** (lista), decisiones pendientes, la tabla antes/después, qué no se hizo. Sin «todo adaptado» si quedan pendientes.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido copiar la plantilla y borrar lo heredado» | Pierde comportamiento y tests, mete 10 000 líneas sin revisar y no deja puntos de retorno. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual. Se sustituyen por otros iguales o más fuertes, nunca se borran |
| «Quitar el login/REST es lo correcto según la skill» | Es un contrato externo: lo decide el usuario, con transición |
| «Hay que reestructurar antes de arreglar la seguridad» | Lo explotable se arregla primero, en el sitio |
| «Cambio gorm por pgx de paso» | Es el paso 7: otro riesgo, con plan de datos |
| «Lo dejo todo en un solo commit y ya» / «las rodajas se parecen, las hago juntas» | Sin commits pequeños no hay marcha atrás ni revisión. Un commit, un ID o un caso de uso |
| «Ya que toco el error, le pongo el código HTTP correcto» | El código de estado es contrato. Decisión pendiente |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
| «Pasa en mi máquina» | `go build`, `vet`, tests y lint tras **cada** paso |
