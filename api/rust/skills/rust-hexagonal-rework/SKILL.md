---
name: rust-hexagonal-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing Rust backend API toward the rust-hexagonal-api conventions, usually after rust-hexagonal-audit: moving handlers/services/models code into domain, application and platform crates, adding CQRS buses, moving authorization into handlers, fixing security findings, without breaking the running system."
---

# Refactor de un proyecto Rust hacia `rust-hexagonal-api`

**Estrangulamiento por rodajas verticales. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que compila, pasa clippy, tests y el test de arquitectura, y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `rust-hexagonal-api` (las reglas) y parte del informe de `rust-hexagonal-audit` (IDs `E C A S D O T X`). Sin informe, **ejecuta primero la skill `rust-hexagonal-audit` completa** (con sus reproducciones): la tabla «antes» de la entrega sale de ahí. El repo `Tutitoos/open-lintel` (carpeta `api/rust`) es **referencia**: clónalo en `/tmp` y copia un patrón concreto (`kit`, `errcode`, el test de arquitectura, un handler) solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/hexagonal`. Sin repositorio o con cambios sin commitear: para y pregunta. Si el entorno bloquea `git checkout`, usa `git worktree add` y trabaja allí.
2. Etiqueta el punto de partida: `git tag rework-base`. **Si hay `target/`, `.env` o artefactos versionados, ábrelos en su propio commit** (`rework(O5): …`, con `.gitignore`); nunca los mezcles con otro paso. Mira `git status` antes de cada commit.
3. Estado verde de partida (`cargo build`, `cargo test`, `cargo clippy` con su configuración). Si ya está rojo, anótalo: no es tuyo, pero no lo empeores. Un test que depende del entorno (BD, red) se aísla sin cambiar lo que comprueba.
4. Lista **qué comportamiento externo existe** (rutas, formas JSON, códigos de estado, tokens, nombres de campos). Es el contrato que no se rompe sin permiso.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: hallazgos `S*`, `A4`, `D4` | Lo explotable hoy no espera a la arquitectura |
| 2 | **Red de seguridad**: tests de caracterización de la rodaja | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: workspace, `[lints]`, test de arquitectura con trinquete, rustfmt, CI | Que lo nuevo ya cumpla desde el primer commit |
| 4 | **Rodajas verticales**, una por caso de uso | El grueso: `C*`, `E*` |
| 5 | **Transversales** independientes: `A2` errores, `A3` paginación, `D2` N+1, `D3` índices, `D5` pool dentro de su transacción (test con el pool a una conexión en rojo antes; el arreglo es pasar `&mut *tx`), `C8` cancelación y timeouts, `C7` reloj, `O*` | Cada una, un commit |
| 6 | **Cambios de contrato externo** (`A1` REST→GraphQL, ids, login) | Solo con aprobación y con transición |
| 7 | **Cambios de stack** (`X1`): framework HTTP, ORM, motor de BD | Último y aparte, con plan de datos |
| 8 | **Cierre**: nueva auditoría, specs OpenSpec del comportamiento que se conserva, verificación completa | Medir y documentar |

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*`: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S1): …`**. **Un commit = un ID**: S1, S2, S3… son commits distintos, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. No muevas código para arreglarlo. Estos pasos **cambian comportamiento a propósito**: antes de empezar, escribe la lista «qué dejará de funcionar» y entrégala en el resumen. Si un arreglo exige migrar datos (contraseñas en claro ⇒ hash), implementa la verificación compatible (comprobar hash y, si no lo es, comparar y re-guardar con hash al iniciar sesión) o deja la migración como decisión pendiente. Nunca bloquees a usuarios existentes sin decirlo.

**S3 con tokens emitidos por otro sistema** (otro servicio, el backend que se está sustituyendo): endurecer la verificación (`exp`, `iss`, `aud`, `sub` obligatorios, algoritmo fijado) invalida los tokens que ese emisor ya firma sin esos claims. Antes del arreglo, decodifica un token real del emisor y escribe qué claims trae; exige solo los que trae hoy y lista el resto como acción del propietario del emisor o decisión pendiente. Nunca rompas el login de los clientes existentes por cumplir la regla.

Un **secreto que estuvo en git está comprometido**: quítalo del código y del repositorio (`.gitignore`, `.env.example`) y deja **la rotación como acción pendiente del propietario**; no reescribas el historial.

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests a nivel HTTP por las rutas actuales que fijan **lo que hace hoy** (códigos de estado, JSON, reglas), con aislamiento propio (BD temporal por test). No borres ni reescribas los tests existentes; solo los sustituyes por otros iguales o más fuertes. **Cambiar el cableado de un test para inyectar estado (la línea que monta la app, un constructor) no es reescribirlo**: se hace sin pedir permiso, en el commit de la rodaja, siempre que las aserciones no cambien. Quitar un `static`/`LazyLock` global (E3) es exactamente ese caso. Si el servicio no se puede construir sin arrancar el proceso, la primera costura es separar la construcción de la app (`fn app(...) -> App`) de `main`.

### Paso 3: andamiaje con trinquete

Convierte el proyecto en workspace sin mover código (el crate actual pasa a `crates/<nombre>` o se queda como miembro raíz) y añade `[workspace.lints]` (`unsafe_code = "forbid"`, `unwrap_used`/`expect_used` en deny **solo para código nuevo**: usa `#![deny]` en los crates nuevos, el heredado queda en warn). Copia el test de arquitectura del esqueleto (`crates/api/tests/architecture.rs`; lee `cargo metadata`; cero dependencias fuera de `serde_json`) y declara en él el legado como excepción explícita y **decreciente** (lista de módulos heredados que aún pueden infringir; cada rodaja migrada sale de la lista). **Comprueba que dispara plantando una dependencia prohibida en un crate nuevo.** Si ya tiene rustfmt/clippy se quedan. Scripts o `Makefile`, y un workflow de CI.

### Paso 4: una rodaja vertical

Elige un caso de uso (primero el más simple de escritura y el más simple de lectura). En este orden, cada pieza con su test:

1. Dominio: newtypes validados, agregado, errores, puerto (trait) (§3).
2. Aplicación: command/query + handler que empieza con `require_principal` y la política (§4), un módulo en gerundio.
3. Adaptador de almacenamiento: **mantén la librería actual** (si es rusqlite o un ORM, implementa el puerto con ella). Cambiarla es el paso 7.
4. Registro en los buses.
5. **El handler HTTP antiguo se convierte en un adaptador fino que llama al bus.** Rutas y JSON idénticos: el contrato externo no se mueve. Pasan los tests del paso 2.
6. Borra el código viejo de esa rodaja cuando nada lo use. Las carpetas heredadas (`controllers/`, `services/`, `models/`…) desaparecen cuando migra **la última** rodaja que las usaba, no antes.

**Los buses forman parte del andamiaje, no son opcionales:** el primer commit de rodaja trae `kit` (Context, Principal, contratos) y los buses de command y query (copiados del esqueleto) y la primera rodaja ya despacha por ellos. Una «arquitectura hexagonal» con handlers que se llaman directamente deja `C2` abierto: no se da por adaptado.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **un solo módulo de caso de uso** (un gerundio) más sus adaptadores y tests. Si aparecen dos módulos en gerundio distintos, divídelo. Hacer varias rodajas «juntas porque son parecidas» es la reescritura por la puerta de atrás.

### Pasos 6 y 7: contrato y stack

Proponer transición, no sustitución. **Códigos de estado, formas de JSON y mensajes de error son contrato**: arreglos como pasar un 500 a 400/404/409 (`A2`) cambian lo que ven los clientes, así que son decisión pendiente salvo que un `S*` los exija. Mantén los handlers REST como adaptadores sobre los buses y **añade** GraphQL al lado; retira REST cuando los consumidores migren. No elimines un endpoint, un login o una forma de ID por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → cargo build + cargo test + cargo clippy -D warnings (en lo nuevo) + test de arquitectura → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** y explica por qué.

**Cada commit debe estar en verde en un clon limpio** (sin `target/`).

**Autoverificación antes de entregar**, en una copia (`cp -R` sin `target/`, o un worktree con `CARGO_TARGET_DIR` compartido para no recompilar todo), commit por commit:
`for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && cargo test --workspace -q || echo "ROJO $c"; done`. Un commit en rojo es un fallo de la entrega. Compara también las rutas HTTP antes y después: deben coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, si ejecutas sin interacción, **no hagas el cambio**, anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: retirar o cambiar una ruta, un JSON, un código de estado, un login o un tipo de ID; cambiar la política de autorización más allá de lo que fija un `S*`; migrar datos; cambiar de framework, de ORM o de BD.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (la skill `rust-hexagonal-audit` completa sobre el estado final, no un vistazo; no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) y la tabla de recuentos por severidad **antes → después**. Sin esa tabla no hay entrega. Un hallazgo cuyo arreglo no pudiste ejecutar (CI no lanzado, imagen no construida) se cuenta como **sin verificar**, no como resuelto.

**Si no llegaste a ejecutar la auditoría completa, la entrega no está terminada**: dilo en la primera línea del resumen y no la cierres como hecha.

Resumen con: pasos hechos (ID ⇒ commit), **cambios de comportamiento** (lista), decisiones pendientes, **acciones que solo puede hacer el propietario** (rotar secretos), la tabla antes/después, qué no se hizo. Sin «todo adaptado» si quedan pendientes.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido copiar la plantilla y borrar lo heredado» | Pierde comportamiento y tests, mete miles de líneas sin revisar y no deja puntos de retorno. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual. Se sustituyen por otros iguales o más fuertes |
| «Quitar el login/REST es lo correcto según la skill» | Es un contrato externo: lo decide el usuario, con transición |
| «Hay que reestructurar antes de arreglar la seguridad» | Lo explotable se arregla primero, en el sitio |
| «Cambio actix por axum y rusqlite por sqlx de paso» | Es el paso 7: otro riesgo, con plan de datos |
| «Las capas de golpe en un commit `rework(hexagonal)` y luego pulo» | Es la reescritura por la puerta de atrás: `git show --stat` con varios módulos en gerundio se divide en un commit por caso de uso |
| «Ya que toco el error, le pongo el código HTTP correcto» | El código de estado es contrato. Decisión pendiente |
| «El secreto ya no está en el código, está arreglado» | Está en el historial: se rota. Acción del propietario |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
| «Pasa en mi máquina» | Build, tests, clippy y arquitectura tras **cada** paso y en un clon limpio |
| «`unwrap()` aquí no puede fallar» | En un handler, lo que el cliente puede provocar es un 500 o una caída: `Result` y error mapeado |
