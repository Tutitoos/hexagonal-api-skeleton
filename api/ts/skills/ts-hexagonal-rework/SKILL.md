---
name: ts-hexagonal-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing TypeScript/Node backend API toward the ts-hexagonal-api conventions, usually after ts-hexagonal-audit: moving controllers/services/models code into domain, application and platform layers, adding CQRS buses, moving authorization into handlers, fixing security findings, without breaking the running system."
---

# Refactor de un proyecto TypeScript hacia `ts-hexagonal-api`

**Estrangulamiento por rodajas verticales. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que compila, pasa typecheck, tests y la puerta de arquitectura, y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `ts-hexagonal-api` (las reglas) y parte del informe de `ts-hexagonal-audit` (IDs `E C A S D O T X`). Sin informe, **ejecuta primero la skill `ts-hexagonal-audit` completa** (con sus reproducciones): la tabla «antes» de la entrega sale de ahí. El repo `Tutitoos/open-lintel` (carpeta `api/ts`) es **referencia**: clónalo en `/tmp` y copia un patrón concreto (`kit/`, `errcode`, la puerta de arquitectura, un handler) solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/hexagonal`. Sin repositorio o con cambios sin commitear: para y pregunta.
2. Etiqueta el punto de partida: `git tag rework-base`. **Si hay `node_modules`, `.env`, `dist` o artefactos versionados, ábrelos en su propio commit** (`rework(O5): …`, con `.gitignore`); nunca los mezcles con otro paso. Mira `git status` antes de cada commit.
3. Estado verde de partida con los scripts del proyecto (typecheck, tests, build). Si ya está rojo, anótalo: no es tuyo, pero no lo empeores. Un test que depende del entorno (base de datos, red) se aísla sin cambiar lo que comprueba.
4. Lista **qué comportamiento externo existe** (rutas, formas JSON, códigos de estado, tokens, nombres de campos). Es el contrato que no se rompe sin permiso.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: hallazgos `S*`, `A4`, `D4` | Lo explotable hoy no espera a la arquitectura |
| 2 | **Red de seguridad**: tests de caracterización de la rodaja | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: puerta de arquitectura con trinquete, `tsconfig` estricto para lo nuevo, lint, CI | Que lo nuevo ya cumpla desde el primer commit |
| 4 | **Rodajas verticales**, una por caso de uso | El grueso: `C*`, `E*` |
| 5 | **Transversales** independientes: `A2` errores, `A3` paginación, `D2` N+1, `D3` índices, `D5` pool dentro de su transacción (test con el pool a una conexión en rojo antes; el arreglo es usar `tx`), `C8` contexto y timeouts, `C7` reloj, `O*` | Cada una, un commit |
| 6 | **Cambios de contrato externo** (`A1` REST→GraphQL, ids, login) | Solo con aprobación y con transición |
| 7 | **Cambios de stack** (`X1`): framework HTTP, ORM, motor de BD, CommonJS→ESM | Último y aparte, con plan de datos |
| 8 | **Cierre**: nueva auditoría, specs OpenSpec del comportamiento que se conserva, `pnpm verify` | Medir y documentar |

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*`: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S1): …`**. **Un commit = un ID**: S1, S2, S3… son commits distintos, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. No muevas código para arreglarlo. Estos pasos **cambian comportamiento a propósito**: antes de empezar, escribe la lista «qué dejará de funcionar» (por ejemplo «un cliente ya no podrá borrar tickets ajenos») y entrégala en el resumen. Si un arreglo exige migrar datos (contraseñas en claro ⇒ hash), implementa la verificación compatible (comprobar hash y, si no lo es, comparar y re-guardar con hash al iniciar sesión) o deja la migración como decisión pendiente. Nunca bloquees a usuarios existentes sin decirlo.

Un **secreto que estuvo en git está comprometido**: quítalo del código y del repositorio (`.gitignore`, `.env.example`) y deja **la rotación como acción pendiente del propietario**; no reescribas el historial.

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests a nivel HTTP por las rutas actuales que fijan **lo que hace hoy** (códigos de estado, JSON, reglas), con aislamiento propio. No borres ni reescribas los tests existentes; solo los sustituyes por otros iguales o más fuertes. Si el heredado falla por estado global, aíslalo sin cambiar lo que comprueba. Si el proyecto no exporta la app sin arrancarla, la primera costura es separar `createApp()` de `listen()`.

### Paso 3: andamiaje con trinquete

Copia `scripts/gates/check-architecture.ts` (cero dependencias; Node ≥ 22.18 o `tsx`) y úsala como `node scripts/gates/check-architecture.ts --src-dir src --since rework-base`: el código heredado no falla, el nuevo o tocado sí. **Comprueba que dispara plantando un import prohibido en un fichero nuevo.** Si el proyecto ya tiene ESLint o Biome, se quedan; si no, `oxlint` y `oxfmt`. `tsconfig.strict.json` solo para `src/domain`, `src/kit` y las carpetas nuevas; el global sube cuando el resto migre. Scripts `typecheck`, `lint`, `arch:check`, `verify` y un workflow de CI.

### Paso 4: una rodaja vertical

Elige un caso de uso (primero el más simple de escritura y el más simple de lectura). En este orden, cada pieza con su test:

1. Dominio: value objects, agregado, errores, puerto (§3).
2. Aplicación: command/query + handler que empieza con `requirePrincipal` y la política (§4), una carpeta en gerundio.
3. Adaptador de almacenamiento: **mantén la librería actual** (si es `node:sqlite` o un ORM, implementa el puerto con ella). Cambiarla es el paso 7.
4. Registro en los buses.
5. **El handler HTTP antiguo se convierte en un adaptador fino que llama al bus.** Rutas y JSON idénticos: el contrato externo no se mueve. Pasan los tests del paso 2.
6. Borra el código viejo de esa rodaja cuando nada lo use. Las carpetas heredadas (`controllers/`, `services/`, `models/`…) desaparecen cuando migra **la última** rodaja que las usaba, no antes.

**Los buses forman parte del andamiaje, no son opcionales:** el primer commit de rodaja trae `kit/` (Context, Principal, contratos) y los buses de command y query (copiados del esqueleto) y la primera rodaja ya despacha por ellos. Una «arquitectura hexagonal» con handlers que se llaman directamente deja `C2` abierto: no se da por adaptado.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola carpeta de caso de uso** (un gerundio) más sus adaptadores y tests. Si aparecen dos carpetas en gerundio distintas, divídelo. Hacer varias rodajas «juntas porque son parecidas» es la reescritura por la puerta de atrás.

### Pasos 6 y 7: contrato y stack

Proponer transición, no sustitución. **Códigos de estado, formas de JSON y mensajes de error son contrato**: arreglos como pasar un 500 a 400/404/409 (`A2`) cambian lo que ven los clientes, así que son decisión pendiente salvo que un `S*` los exija. Por ejemplo, mantener los handlers REST como adaptadores sobre los buses y **añadir** GraphQL al lado; retirar REST cuando los consumidores migren. No elimines un endpoint, un login o una forma de ID por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → typecheck + tests + puerta de arquitectura → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** (`git reset --hard` al último commit) y explica por qué.

**Cada commit debe estar en verde en un clon limpio** (con las dependencias instaladas), no solo en tu máquina.

**Autoverificación antes de entregar**, en una copia (`cp -R`, sin `node_modules`), commit por commit:
`for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && <instalar> && <typecheck> && <test> || echo "ROJO $c"; done`. Un commit en rojo es un fallo de la entrega. Compara también las rutas HTTP antes y después (`git show rework-base:<fichero de rutas>`): deben coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, si ejecutas sin interacción, **no hagas el cambio**, anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: retirar o cambiar una ruta, un JSON, un código de estado, un login o un tipo de ID; cambiar la política de autorización más allá de lo que fija un `S*`; migrar datos; cambiar de framework, de ORM o de BD.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (la skill `ts-hexagonal-audit` completa sobre el estado final, no un vistazo; no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) y la tabla de recuentos por severidad **antes → después**. Sin esa tabla no hay entrega. Un hallazgo cuyo arreglo no pudiste ejecutar (CI no lanzado, imagen no construida) se cuenta como **sin verificar**, no como resuelto.

**Si no llegaste a ejecutar la auditoría completa, la entrega no está terminada**: dilo en la primera línea del resumen y no la cierres como hecha. Los recuentos «antes → después» salen de esa auditoría, no de unos cuantos `grep`.

Resumen con: pasos hechos (ID ⇒ commit), **cambios de comportamiento** (lista), decisiones pendientes, **acciones que solo puede hacer el propietario** (rotar secretos), la tabla antes/después, qué no se hizo. Sin «todo adaptado» si quedan pendientes.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido copiar la plantilla y borrar lo heredado» | Pierde comportamiento y tests, mete miles de líneas sin revisar y no deja puntos de retorno. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual. Se sustituyen por otros iguales o más fuertes, nunca se borran |
| «Quitar el login/REST es lo correcto según la skill» | Es un contrato externo: lo decide el usuario, con transición |
| «Hay que reestructurar antes de arreglar la seguridad» | Lo explotable se arregla primero, en el sitio |
| «Cambio Express por Hono y `node:sqlite` por `pg` de paso» | Es el paso 7: otro riesgo, con plan de datos |
| «Las capas de golpe en un commit `rework(hexagonal)` y luego pulo» | Es la reescritura por la puerta de atrás: `git show --stat` con varias carpetas en gerundio se divide en un commit por caso de uso |
| «Lo dejo todo en un solo commit y ya» / «las rodajas se parecen, las hago juntas» | Sin commits pequeños no hay marcha atrás ni revisión. Un commit, un ID o un caso de uso |
| «Ya que toco el error, le pongo el código HTTP correcto» | El código de estado es contrato. Decisión pendiente |
| «El secreto ya no está en el código, está arreglado» | Está en el historial: se rota. Acción del propietario, nunca un hecho tuyo |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
| «Pasa en mi máquina» | Typecheck, tests y puerta tras **cada** paso y en un clon limpio |
