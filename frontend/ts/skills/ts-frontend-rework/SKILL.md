---
name: ts-frontend-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing TypeScript/React frontend toward the ts-frontend conventions, usually after ts-frontend-audit: moving pages/components/utils into features, fixing security findings (secrets, XSS, redirects, payloads), adding the architecture gate and tests, without breaking the running app."
---

# Refactor de un frontend TypeScript hacia `ts-frontend`

**Estrangulamiento por rodajas verticales. Nunca reescritura ni copiar la plantilla encima. Cada paso es un commit que construye, pasa los tests y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `ts-frontend` (las reglas) y parte del informe de `ts-frontend-audit` (IDs `E C S D I T O X`). Sin informe, haz primero la auditoría completa. El repo `Tutitoos/open-lintel` (carpeta `frontend/ts`) es **referencia**: clónalo en `/tmp` y copia un patrón concreto (la puerta `scripts/gates/check-architecture.ts`, `env.server.ts`, una política con su test) solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/frontend`. Sin repositorio o con cambios sin commitear: para y pregunta.
2. Etiqueta el punto de partida: `git tag rework-base`. **Si `node_modules`, `.env` o `dist` están versionados o sin `.gitignore`, arréglalo primero y en su propio commit** (`rework(S3): …`); nunca los metas en un commit de otro paso.
3. Estado de partida: `build`, tests y `tsc --noEmit`. Si algo ya está rojo, anótalo: no es tuyo, pero no lo empeores. Un test que depende de la red real o del entorno se aísla sin cambiar lo que comprueba.
4. Lista **el contrato externo**: URLs y parámetros de consulta, peticiones al API (método, ruta, **cabeceras**, forma y **tipos** del cuerpo), formato y almacenamiento del token, claves de `localStorage`. No se cambia sin permiso.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: hallazgos `S*` | Lo explotable hoy no espera a la arquitectura |
| 2 | **Red de seguridad**: tests de caracterización de la rodaja | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: puerta de arquitectura con trinquete, TypeScript estricto solo para lo nuevo, CI | Que lo nuevo ya cumpla desde el primer commit |
| 4 | **Rodajas verticales**, una por feature | El grueso: `E*`, `C*` |
| 5 | **Transversales** independientes: `I1` i18n, `I2` accesibilidad, `D1` validación, `D2` carreras, `D3` N+1, `O4` error boundary, `O3` entorno | Cada una, un commit |
| 6 | **Cambios de contrato externo**: URLs, cabeceras, forma del cuerpo, token | Solo con aprobación y con transición |
| 7 | **Cambios de stack** (`X1`): SPA → framework con servidor, otra librería de estado | Último y aparte |
| 8 | **Cierre**: nueva auditoría, verificación commit a commit | Medir y documentar |

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*`: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S4): …`**. **Un commit = un ID**: S3, S4, S5… son commits distintos aunque toquen el mismo fichero, y el test rojo se commitea **con** su arreglo, no en otro. No muevas código para arreglarlo. Estos pasos **cambian comportamiento a propósito**: antes de empezar, escribe la lista «qué dejará de funcionar» y entrégala en el resumen.

**Cada commit debe estar en verde en un clon limpio**, no solo en tu máquina: si dejar de versionar `.env` (u otro fichero ignorado) rompe un test o el build porque dependían de él, arregla eso **en el mismo commit** (aísla el test con datos propios). Un commit en rojo al comprobarlo es un fallo, aunque el siguiente lo repare.

Lo que un frontend **no puede** cerrar solo:
- **S1/S2:** añade el guard de ruta como UX y deja escrito en el resumen que **el backend debe aplicar la política**. No lo marques resuelto. Cambiar dónde se guarda el token (cookie `httpOnly`) exige al backend: decisión pendiente (paso 6).
- **S3:** quita el secreto del bundle, deja de versionar `.env`, añade `.gitignore` y `.env.example`. **La clave ya está filtrada en el historial: dilo y marca como acción pendiente del propietario que la rote.** No reescribas el historial.

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests (Testing Library) por las rutas actuales, con el módulo de API o `fetch` aislado, que fijan **lo que hace hoy**: qué se pinta para cada rol, qué se envía, a dónde se redirige. Añade el test de permisos que falta (T1). No borres ni reescribas los tests existentes; solo los sustituyes por otros iguales o más fuertes.

### Paso 3: andamiaje con trinquete

- **Si el proyecto ya tiene linter y formateador, se quedan.** No cambies Biome por Oxlint ni al revés. Si no hay ninguno, usa Oxlint y Oxfmt como en el esqueleto.
- Copia `scripts/gates/check-architecture.ts` (y su test) del esqueleto y ejecútala con `node scripts/gates/check-architecture.ts --app-dir src --since rework-base`: el código heredado no falla, lo nuevo o tocado sí. Para que reconozca `@/`, añade el alias `@ → src` en `tsconfig` y en Vite. Comprueba que dispara **plantando una violación** en un fichero nuevo.
- TypeScript estricto solo para lo nuevo: un `tsconfig.strict.json` que incluya `src/features/**` con `strict`, `noUncheckedIndexedAccess` y `exactOptionalPropertyTypes`; el global sube cuando el resto migre.
- Scripts `typecheck`, `lint`, `arch:check`, `verify` y un workflow de CI que los ejecute.

### Paso 4: una rodaja vertical

Elige una feature (primero la más simple). En este orden, cada pieza con su test:

1. `types/` y `schemas/` (zod): contrato y validación de entrada (D1).
2. `domain/`: las reglas y permisos que estaban en la vista (C2), puras y con tabla de casos.
3. `clients/`: las peticiones que estaban en la página (C1). **Las mismas peticiones**: método, ruta, cabeceras y forma.
4. `components/` y `pages/` de la feature; la ruta o página antigua se convierte en un adaptador fino que la importa por `@/features/<f>`.
5. `index.ts` con exports explícitos.
6. Borra el código viejo cuando nada lo use. Las carpetas heredadas (`components/ pages/ utils/`) desaparecen cuando migra **la última** feature que las usaba.

En una SPA no hay `server/`: no lo inventes. La política autoritativa vive en el backend; `domain/` guarda la copia que decide qué se pinta, y eso queda dicho.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola feature** más sus tests. Si aparecen dos features, divídelo.

### Pasos 6 y 7: contrato y stack

Proponer transición, no sustitución. **Son contrato y no se cambian por decisión propia:** URLs y rutas, cabeceras (**quitar `X-Api-Key` o cualquier otra rompe al backend**), tipos del cuerpo (`price` como número en vez de cadena), formato de token, claves de almacenamiento, y qué se hace con un token caducado. Pasar a un framework con servidor o cambiar la librería de estado es otro proyecto con aprobación.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → build + tests + typecheck de lo nuevo + lint + arch:check → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** (`git reset --hard` al último commit) y explica por qué.

**Autoverificación antes de entregar**, en una copia (`cp -R` sin `node_modules`, luego instala), commit por commit:
`for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && <build> && <test> || echo "ROJO $c"; done`. Un commit en rojo es un fallo de la entrega. Compara también la lista de rutas y de peticiones al API antes y después: deben coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, si ejecutas sin interacción, **no hagas el cambio**, anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: cambiar una URL, una cabecera, la forma o los tipos de una petición, el formato o almacenamiento del token, el comportamiento con un token caducado, la política más allá de lo que fija un `S*`, una librería de estado o de rutas, o el modelo SPA/SSR.

## 4. Entrega

**Obligatorio: nueva auditoría** (la skill `ts-frontend-audit` completa sobre el estado final, no un vistazo) y la tabla de recuentos por severidad **antes → después**. Sin esa tabla no hay entrega.

Resumen con: pasos hechos (ID ⇒ commit), **cambios de comportamiento** (lista), decisiones pendientes, acciones que solo puede hacer el propietario (rotar claves), la tabla antes/después, qué no se hizo. Sin «todo adaptado» si quedan pendientes.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido copiar la plantilla y borrar lo heredado» | Pierde comportamiento y tests y no deja puntos de retorno. Rodajas |
| «Hago higiene, seguridad y refactor en un solo commit» | Sin commits pequeños no hay marcha atrás ni revisión. Un commit, un ID o una feature |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual. Se sustituyen por otros iguales o más fuertes |
| «Ya que estoy, cambio el linter a mi favorito» | Si ya hay uno, se queda. Cambiarlo es ruido en cada fichero |
| «Esa cabecera sobra, la quito» | Es contrato con el backend. Decisión pendiente |
| «Arreglo el tipo del precio de paso» | Cambia el cuerpo de la petición. Decisión pendiente |
| «Con el guard de ruta ya está cerrado» | Es UX. La política la aplica el backend: queda pendiente |
| «Rotar la clave es cosa de otros, no lo menciono» | Se menciona siempre como acción pendiente del propietario; nunca como hecho |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
| «Pasa en mi máquina» | Build, tests, `tsc` de lo nuevo, lint y puerta tras **cada** paso |
