---
name: ts-frontend-audit
description: "Use when asked to audit, review, validate or measure how much an existing TypeScript/React frontend (one not created from the template) follows the ts-frontend conventions: feature layout, layer boundaries, server-authoritative security, sessions and secrets, input validation, i18n, accessibility, tests, tooling. Read-only; produces the findings report that ts-frontend-rework consumes."
---

# Auditoría de un frontend TypeScript contra `ts-frontend`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`ts-frontend-rework`) lo consume.**

Las reglas viven en `ts-frontend`: léela antes (§1 estructura, §3 fronteras, §5 seguridad, §7 tests). Esta skill **no las repite**: da el método, el catálogo de hallazgos con IDs estables y el formato del informe.

## 1. Inventario (un minuto)

`package.json` (framework, versiones, scripts), `tsconfig.json` (`strict`), árbol de `src/` o `app/` (carpeta a la que apunta el alias `@/`), rutas, `git status` y último commit, `git ls-files` (¿`.env`, `node_modules` versionados?). Estado de partida **sin tocar su configuración**: `build`, `test` y `tsc --noEmit` si existen; anota el resultado tal cual. Si el proyecto ya trae linter, formateador o una puerta de arquitectura, ejecútalos: sus violaciones son hallazgos medidos.

## 2. Pase mecánico (lo medible se mide)

```sh
git ls-files | grep -E '(^|/)(\.env|node_modules)(/|$)'                                              # S3 higiene
grep -rnE '(KEY|SECRET|TOKEN|PASS)[A-Z_]*\s*=' -i .env* 2>/dev/null                                 # S3 ¿lleva prefijo público (VITE_, NEXT_PUBLIC_)?
grep -rnE 'dangerouslySetInnerHTML|innerHTML\s*=|insertAdjacentHTML|\beval\(|new Function' --include=*.ts --include=*.tsx src app 2>/dev/null   # S4
grep -rnE 'localStorage|sessionStorage|atob\(|jwtDecode|jwt-decode' --include=*.ts --include=*.tsx src app 2>/dev/null   # S2 (¿es un token o una preferencia?)
grep -rnE 'location(\.href)?\s*=|navigate\(.*(next|redirect|returnTo)' --include=*.ts --include=*.tsx src app 2>/dev/null # S7
grep -rnE 'console\.(log|debug|info)|\.stack\b' --include=*.ts --include=*.tsx src app 2>/dev/null  # S5
grep -rnE 'JSON\.stringify\((form|values|data|state)\)' --include=*.tsx src app 2>/dev/null         # S6
grep -rnE '\bfetch\(|axios\.|\bapi\(' --include=*.tsx src app 2>/dev/null                           # C1: ¿en componentes y páginas?
grep -rnE '<(div|span)[^>]*onClick' --include=*.tsx src app 2>/dev/null                             # I2
grep -rnE 'useEffect\(|AbortController|location\.reload' --include=*.tsx --include=*.ts src app 2>/dev/null   # D2
grep -rnE ':\s*any\b|as any|@ts-ignore|@ts-nocheck' --include=*.ts --include=*.tsx src app 2>/dev/null       # O1
grep -rnE '"strict"' tsconfig*.json 2>/dev/null                                                     # O1
ls -a | grep -iE 'oxlint|eslint|biome|prettier|oxfmt|\.github'; ls .github/workflows 2>/dev/null   # O2
grep -rnE '>\s*[A-Z][a-záéíóú]+( [A-Za-záéíóú]+)*\s*<|placeholder="[A-Za-z]' --include=*.tsx src app 2>/dev/null | head -40   # I1
```

Si un hook (por ejemplo el de Kivgraph: `STOP: … regular expression groping for a name the graph already knows`) bloquea estos `grep`, no cambies de método ni los des por no medibles: crea el script de `/tmp` con la herramienta de escritura de ficheros (el hook también escanea los heredocs de `bash`) y ejecútalo con `KIVGRAPH_DISABLE_HOOK=1` puesta en el **entorno de la herramienta `bash`**, no con `export` dentro del texto del comando: `bash /tmp/audit.sh`. Agrupa todos los greps en ese script. Di en el informe que lo hiciste así.

Cada coincidencia se **lee** antes de clasificarla: `localStorage` para un tema no es S2.

## 3. Pase de criterio: catálogo de hallazgos

Recorre **cada ruta/página** preguntando quién puede verla y qué puede hacer desde ella (S1), y cada formulario preguntando qué viaja al servidor (S6). Cita siempre la regla de `ts-frontend` (§).

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Organización por tipo técnico (`components/ pages/ utils/ hooks/` en la raíz) en vez de features; cajón de sastre `utils`/`helpers` (§1) | árbol | alta |
| E2 | Features sin API pública; imports a internals de otra feature; barrels con `export *` (§3) | imports | media |
| E3 | Estado global mutable (objeto exportado, singleton) escrito desde varios módulos (§2) | `export const state` | media |
| C1 | Peticiones y mutaciones dentro de páginas y componentes (§4) | `fetch`/`api(` en `.tsx` | alta |
| C2 | Regla de negocio o de permisos en la vista (§1 `domain/`, §4) | `if` con precios, roles, estados en JSX | alta |
| C4 | Sin capa de primitivas UI; controles reinventados en cada pantalla (§6) | ausencia | baja |
| C5 | Ruta gruesa: loader/action con reglas o formularios dentro (§4) | rutas | media |
| S1 | Autorización solo en la interfaz (enlace oculto, página accesible por URL) o ausente en la operación (§5) | por cada ruta: ¿quién? | crítica; **ver §4: el servidor puede estar fuera del repo** |
| S2 | Token en `localStorage`/`sessionStorage`, o rol decodificado en el navegador y tratado como verdad (§5) | `atob`, `jwtDecode`, storage | alta |
| S3 | Secreto en el bundle (`VITE_*KEY`), `.env` versionado, sin `.env.example` (§5) | `git ls-files`, `.env` | crítica |
| S4 | HTML de usuario sin sanear (`dangerouslySetInnerHTML`, `innerHTML`) (§5) | grep | crítica |
| S5 | Tokens o cabeceras en `console`; error crudo de servidor o librería mostrado al usuario (§5) | `console.log`, `error.message` en JSX | alta |
| S6 | Se envía el objeto de formulario entero, con campos de identidad o rol (§5) | `JSON.stringify(form)` | alta |
| S7 | Redirección abierta (`next`, `returnTo` sin validar) (§5) | `location.href = param` | alta |
| D1 | Sin validación de entrada en el borde (sin schema) (§4) | formularios | media |
| D2 | Efectos sin cancelación (carrera), recarga completa tras mutar (`location.reload`) (§4) | `useEffect` + `fetch` | media |
| D3 | N+1: una petición por elemento de una lista (§4) | `await` en bucle | media |
| I1 | Textos de usuario literales, o idiomas mezclados (§6) | JSX | media |
| I2 | `div`/`span` con `onClick`, inputs sin `label` (§6) | grep | media |
| T1 | Sin tests de permisos ni de qué ve cada rol (§7) | tests existentes | alta |
| T2 | Tests que solo comprueban que «renderiza» o que dependen de la red real (§7) | leer los tests | media |
| T3 | Sin e2e (§7) | ausencia | baja |
| O1 | `strict: false`, `any`, `@ts-ignore`, `tsc` falla (§8) | `tsconfig`, grep | media |
| O2 | Sin linter, formateador, puerta de arquitectura ni CI (§8) | ficheros | media |
| O3 | Variables de entorno leídas sin validar (§5) | `import.meta.env.X` suelto | baja |
| O4 | Sin `ErrorBoundary`: una excepción deja la app en blanco (§4) | ausencia | media |
| X1 | Stack distinto (SPA sin servidor, otro framework, otra librería de estado) (§Stack) | `package.json` | info: se decide aparte |

**Severidad (observable):** *crítica* = explotable hoy o filtra secretos; *alta* = impide la arquitectura o deja la seguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = una feature, L = transversal o cambia un contrato externo.

## 4. Evidencia y lo que no se puede verificar

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando), **reproducido** o **leído**. Una vulnerabilidad (S1–S7) **no se afirma sin reproducirla o sin marcarla `leído`**. Para reproducir sin tocar el proyecto: `cp -R` a `/tmp` (sin `node_modules` ni `.git` pesados si no hacen falta) y escribe allí un test: renderizar la ruta con un usuario sin permiso, inyectar `<img src=x onerror=...>` en el campo que llega a `dangerouslySetInnerHTML`, comprobar que el bundle de `dist/` contiene la clave. Si no puedes ejecutar, dilo.

**Un frontend no puede cerrar S1/S2 por sí solo.** Si el servidor que aplica los permisos no está en el repositorio, el hallazgo se mantiene (la interfaz no es autoridad) pero la sección **«Qué no comprobé»** debe decir que no se verificó si el backend lo impide. Nunca lo des por bueno ni por explotable sin esa frase.

## 5. Informe (formato fijo)

```markdown
# Auditoría ts-frontend: <proyecto> (<fecha>, commit <sha>)

## Resumen
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: build/test/tsc/lint = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `ts-frontend-rework`
```

- Un ID del catálogo por incidencia; si se repite en varios sitios, una fila con todos los `fichero:línea`.
- **Los recuentos del resumen se cuentan de la tabla, fila a fila, al terminar** (un informe de prueba decía «Altos 10 · Medios 8» con 8 altas y 10 medias en la tabla). Escribe la tabla primero y el resumen después.
- **`Depende de`:** los `S*` se arreglan **en el sitio** y no dependen de ningún `C*`/`E*` (déjalo en `—`); solo pueden depender de otro `S*`.
- **Ya cumple** no puede estar vacío.
- **Decisiones de producto:** URLs, forma de las peticiones al API, cabeceras, formato y almacenamiento del token, pasar de SPA a un framework con servidor, cambiar de librería de estado. Nunca las decidas tú.
- Guarda el informe en `docs/ts-frontend-audit.md` **solo si te lo piden**.

## 6. Qué NO es hallazgo

Usar React, Vite o React Router. Una SPA **por sí sola** (solo X1, como decisión). `localStorage` para una preferencia (tema, idioma). Una variable `VITE_API_URL` pública. Redux u otra librería de estado bien usada. `key={item.id}`. Un `useEffect` con cancelación correcta.

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad |
| Recomendar «reescribir con la plantilla» | Ruta incremental: `ts-frontend-rework` |
| Dar por bueno el servidor sin verlo | §4: va a «Qué no comprobé» |
| Contar `node_modules` versionado como hallazgo del proyecto cuando lo creó tu copia | Comprueba `git ls-files` en el original, no en tu copia |
| Marcar todo `localStorage` como S2 | Solo el token; lee cada coincidencia |
| Marcar la SPA como crítica | X1, info |
| Hallazgos sin `fichero:línea` | Sin ubicación no se puede arreglar |
| Listar 40 filas sin orden | Por severidad y dependencia (S antes que C antes que X) |
| Modificar el proyecto «de paso» | Solo lectura. Las pruebas van en una copia en `/tmp` |
