---
name: ts-frontend
description: "Use when creating, extending or reviewing a TypeScript frontend (new project, new feature/module, new page or route, loader/action, form, shared component, i18n, auth/session, tests, folder layout, architecture gate) that must follow the feature-first layout with React Router framework mode, Vite, zod, Tailwind and server-authoritative security."
---

# Frontend TypeScript por features (React Router · Vite)

Convención para frontends TypeScript. Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `frontend/ts`. `pnpm verify` pasa, 16 specs e2e pasan contra el build de producción y la imagen Docker construye. Esta skill vive en ese repo (`frontend/ts/skills/ts-frontend/SKILL.md`): no hay otra copia. Para leer los patrones, clónalo: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/frontend/ts` (o, si ya trabajas dentro de una copia, lee el código directamente).

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/frontend/ts <nombre>`, quita `skills` y `testdata`, y verifica con `pnpm install && pnpm verify`. Sustituye `courses` por tu dominio e implementa los adaptadores en `app/lib/services/`.
**Código nuevo en un proyecto existente:** leer primero la feature equivalente del esqueleto y repetirla. Si el repo ya tiene su propio patrón para algo, manda el del repo.
**Proyecto existente que no sigue esto:** `ts-frontend-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `ts-frontend-rework` lo adapta por rodajas, sin reescribir. Nunca copies el esqueleto encima de un proyecto vivo. Si `skill://ts-frontend-audit` o `skill://ts-frontend-rework` no resuelven, léelas por ruta: `~/.omp/agent/skills/ts-frontend-<audit|rework>/SKILL.md`, o `frontend/ts/skills/ts-frontend-<audit|rework>/SKILL.md` en el repo `open-lintel`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** React Router en modo framework (SSR) · Vite · TypeScript estricto (`noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`) · zod · Tailwind · Vitest + Testing Library · Playwright · Oxlint + Oxfmt · pnpm.
**Principio:** las dependencias apuntan al dominio de la feature y el servidor es la autoridad. Lo hace cumplir `pnpm arch:check` (`scripts/gates/check-architecture.ts`), no tu memoria: si falla, la arquitectura está mal, no la puerta. Cada mensaje de la puerta dice cómo arreglarlo.

## 1. Estructura

```text
app/
  routes.ts            tabla de rutas: URLs, IDs, jerarquía
  routes/              adaptadores finos del framework
  features/<feature>/  dominio completo: contratos, reglas, operaciones y pantalla
  components/ui/       primitivas  →  components/patterns/ bloques compartidos
  site/                superficie pública (opcional), sin UI compartida con el panel
  lib/                 entorno, servicios (adaptadores), guards de ruta
  i18n/                locales y mensajes tipados
scripts/gates/         puerta de arquitectura + sus tests
e2e/                   Playwright
```

**Feature:** `index.ts` y solo estas carpetas, y solo las que tengan código real: `clients/ components/ domain/ hooks/ pages/ preview/ schemas/ server/ store/ types/` (+ `tests/<capa>/` espejo del código). Nunca `utils/ lib/ shared/ services/`, carpetas vacías, `.gitkeep`, ni ficheros sueltos en la raíz de la feature.

| Carpeta | Responsabilidad exclusiva | Ejemplo |
|---|---|---|
| `types/` | contratos y puertos (`CourseStore`); sin efectos | `course-types.ts` |
| `schemas/` | validación zod, defaults, normalización; browser-safe | `course-schema.ts` |
| `domain/` | reglas puras: políticas, orden, construcción de payloads | `course-policy.ts` |
| `server/` | operaciones con efectos y autorización; sufijo `.server.ts` | `courses.server.ts` |
| `components/` `pages/` `hooks/` | UI local, composición de pantalla, coordinación React | `CourseForm.tsx` |
| `index.ts` | API pública **browser-safe**, exports explícitos | sin `export *` |
| `server/index.server.ts` | API pública **servidor**, exports explícitos | lo importan las rutas |

## 2. Qué es obligatorio y qué depende

| Obligatorio siempre | Depende de si hay un caso real |
|---|---|
| API pública por entorno (`index.ts` / `server/index.server.ts`) | `store/` solo para estado cliente compartido; antes, loader/form/fetcher |
| Autorización en la operación del servidor | `clients/` solo si el navegador habla con un endpoint propio; con loader/action no hace falta |
| Validación allowlist en el servidor | `preview/` solo si representa de verdad el contrato editado |
| Textos de usuario **nunca** literales: mensajes tipados desde el día 1, aunque haya un solo idioma | `app/site/` solo si hay superficie pública |
| Tests de la política antes de la operación | |
| `pnpm verify` y la puerta en CI | |

No fabriques código para llenar carpetas: ni hooks triviales, ni stores sin estado, ni tests vacíos.

## 3. Fronteras (la puerta las impone)

- **Navegador vs servidor.** `types schemas domain components pages hooks store clients preview` no importan `server/` ni `*.server.ts`, ni directa ni transitivamente. `server/` no importa componentes, hooks ni store.
- **Otra feature:** solo `@/features/<f>` (navegador) o `@/features/<f>/server/index.server` (servidor). Nunca sus internals. Dentro de la feature se importa el módulo propietario, no el barrel propio.
- **Rutas finas:** una feature nunca importa `routes/`, ni tipos de loader/action. Define el contrato en la feature; la ruta lo consume.
- **Dos superficies:** `app/site` no importa features, componentes, store, hooks ni rutas; el panel no importa `@/site`. Los textos entran por props.
- `@/` entre carpetas, `./` entre hermanos; `import type` de nivel superior; sin ciclos (`import/no-cycle`).

## 4. Rutas y datos

```text
ruta → guard de sesión → operación server de la feature (autoriza → valida → escribe) → resultado serializable → página de la feature
```

- La ruta obtiene params, **autentica** (`requireSessionPrincipal`), delega loader/action y renderiza la página. Nada de formularios, reglas ni peticiones a adaptadores en la ruta.
- La operación empieza por `requireAuthenticated(principal)`, aplica la **política del dominio**, valida con el schema allowlist y **solo `parsed.data` llega al almacén**. Identidad y propiedad vienen de la sesión, nunca del cuerpo (`authorId` lo pone el servidor).
- Devuelve contratos serializables y códigos de error propios (`TITLE_REQUIRED`), nunca excepciones ni mensajes de librería. El `ErrorBoundary` no pinta el error crudo.
- Los adaptadores se eligen en un solo sitio (`lib/services/services.server.ts`); un adaptador provisional **falla cerrado**: sin fuente de datos real el proceso sale al arrancar. El modo test (`APP_TEST_MODE=1`) solo existe con `APP_ENV=local`.

## 5. Seguridad

- **Autoridad en el servidor.** Ocultar un enlace o un botón es UX, no autorización. Una ruta protegida se protege en la ruta y en la operación.
- **Sesión:** cookie `httpOnly`, `sameSite`, `secure` en producción, firmada; guarda solo el id de usuario y relee rol y correo del directorio en cada petición. Nada de tokens en `localStorage`, y nada de confiar en un JWT que el navegador decodifica.
- **Secretos:** nada con prefijo público (`VITE_*`, `import.meta.env`) que no sea público. `.env` fuera de git, con `.env.example`. El entorno se valida con zod y falla cerrado (`env.server.ts`): fuera de `local` exige `SESSION_SECRET` de 32+ bytes.
- **HTML:** no `dangerouslySetInnerHTML` con contenido de usuario; renderiza texto. Si hace falta HTML, sanea con una librería de saneado y cubre el caso con un test.
- **Redirecciones:** `next`/`returnTo` solo rutas relativas del propio sitio.
- **Cuerpos:** allowlist (zod); nunca reenviar un objeto de formulario entero.
- **Logs y errores:** nada de tokens, cabeceras ni cuerpos en `console`; el usuario ve un mensaje nuestro, no el de la librería.
- **Un decodificador no sustituye a la verificación**: si el navegador lee claims, solo sirven para pintar.

## 6. UI, i18n y accesibilidad

- Capas: `components/ui` (primitivas) → `components/patterns` (bloques genéricos) → features. **Regla de dos:** lo que necesita una segunda feature sube a `patterns` con nombre genérico; no se copia.
- Controles reales: `button`, `a`, `label` + `input`, `form`. Nunca `div`/`span` con `onClick`.
- Mensajes en `app/i18n/messages.ts`, tipados contra el locale base: una clave que falta no compila. La ruta lleva el locale (`/:locale/...`) y se valida (404 si no existe).

## 7. Tests (primero)

Test-first: escribe el test rojo, luego el código. Lo que el esqueleto ya demuestra:

| Qué | Cómo |
|---|---|
| **Política** | tabla por rol: el denegado **no llega al almacén** (`expect(store.add).not.toHaveBeenCalled()`) |
| **Entrada** | casos inválidos: campo ausente, vacío, demasiado largo; campos extra ignorados |
| **Entorno** | `loadEnv` falla cerrado fuera de `local` |
| **Sesión** | ida y vuelta de la cookie y cookie manipulada |
| **Componente** | Testing Library por rol accesible, no por clase |
| **Puerta** | proyectos temporales con violaciones plantadas: cada regla dispara |
| **E2E** | humo sobre **todas las rutas** (la lista sale de `react-router routes --json`; una ruta nueva sin clasificar falla), cero `pageerror`/`console.error`, cero claves i18n crudas; flujos de login, denegado desde el servidor y cierre de sesión |

Vitest en `tests/<capa>/` de cada feature; Playwright contra el **build de producción** en modo test.

## 8. Herramientas

`pnpm verify` = `typecheck` (typegen + `tsc --noEmit`) + `lint` (Oxlint) + `format:check` (Oxfmt) + `arch:check` + `test` + `build`. CI añade e2e. `pnpm arch:check --since <rev>` y `--app-dir <dir>` existen para adoptar la puerta en un proyecto heredado (ver `ts-frontend-rework`).

## 9. Checklist de un cambio

1. Test rojo de la política y de la entrada (§7).
2. Contratos en `types/` y `schemas/`; reglas en `domain/`; operación en `server/` empezando por `requireAuthenticated`.
3. Entrada en `index.ts` / `index.server.ts` **solo** si otra capa la necesita.
4. Ruta fina; clasifícala en `e2e/smoke/routes.spec.ts`.
5. Textos en `messages.ts` para todos los locales.
6. `pnpm verify`, y e2e si tocaste rutas o sesión.

## 10. Errores frecuentes

| Error | Corrección |
|---|---|
| Validar la configuración de forma perezosa | El servidor responde `/health` y falla en cada página. Valida al cargar el módulo y comprueba arrancando el build con la configuración mala |
| Castear `issues[0].message` de zod a tu tipo de error | Un campo ausente devuelve el texto de zod. Mapea tus códigos y deja un valor por defecto |
| Guardar rol o correo en la cookie | Guarda el id; relee el usuario en cada petición para que un cambio de rol sea inmediato |
| Autorizar en la ruta o en el componente | Va en la operación del servidor, con test del caso denegado |
| «Es solo un botón, lo escondo» | Se oculta **y** se deniega en el servidor |
| Importar `lib/env.server` desde un componente | La puerta lo marca (`server-boundary`): pasa el dato por el loader |
| Crear `utils/` o `shared/` en la feature | Cada responsabilidad tiene su carpeta; lo compartido sube a `components/patterns` o `lib` |
| Un adaptador «provisional» que devuelve datos | Debe fallar cerrado fuera de `APP_TEST_MODE` |
| Usar `Set` para una tabla estática de cadenas | `Record<string, true>` |

## 11. Gotchas verificados construyéndolo

Ver el `README.md` del esqueleto (`frontend/ts`), sección «Gotchas» (versiones compatibles con Node 25, `localStorage` experimental de Node bajo jsdom, corepack ausente en las imágenes, `git diff --relative`, clics de Playwright que cancelan el POST, consola del navegador en respuestas 4xx).
