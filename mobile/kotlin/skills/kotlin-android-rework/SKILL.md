---
name: kotlin-android-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing Android app in Kotlin/Java toward the kotlin-android conventions, usually after kotlin-android-audit: breaking up god Activities and singleton objects, moving credentials to Keystore, fixing cleartext/TLS/exported component/deep link/WebView/SQL/serialization findings, removing leaks and data races, introducing interfaces, coroutines, Gradle modules, tests and an architecture gate, without breaking what ships today."
---

# Refactor de una app Android hacia `kotlin-android`

**Estrangulamiento por rodajas. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que compila, pasa los tests y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `kotlin-android` (las reglas) y parte del informe de `kotlin-android-audit` (IDs `E C S K O T X A`). Sin informe, **ejecuta primero la skill `kotlin-android-audit` completa**: la tabla «antes» de la entrega sale de ahí. `Tutitoos/open-lintel`, carpeta `mobile/kotlin`, es **referencia**: clónalo en `/tmp` y copia un patrón concreto solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/kotlin-android`. Sin repositorio o con cambios sin commitear: para y pregunta. Si el entorno bloquea `git checkout`, usa `git worktree add`.
2. `git tag rework-base`. **Artefactos versionados** (`build/`, `.gradle`, `.idea`, `local.properties`, `*.apk`, keystores) se quitan en su propio commit con `.gitignore` (`rework(O5): …`); nunca los mezcles con otro paso. Un keystore de firma versionado está comprometido: acción del propietario.
3. **Estado de partida:** compila y ejecuta los tests y el lint existentes (JDK compatible con el AGP del proyecto) y anota el resultado. Si ya está rojo, no es tuyo, pero no lo empeores.
4. Lista **el comportamiento externo**: `applicationId`, esquema URL y app links, formato de ficheros locales, claves de `SharedPreferences` ya desplegadas, protocolo y rutas del backend, componentes exportados que otras apps usan. Es contrato: no se rompe sin permiso.
5. **Nunca contra el backend real** mientras trabajas: servidor local de prueba.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: `S*`, y `A2`/`K3` si filtran o cuelgan | Lo explotable hoy no espera a la estructura |
| 2 | **Red de seguridad**: tests de caracterización | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: módulos Gradle (`:core`, `:infrastructure`, `:features`) mínimos, catálogo de versiones, lint/formateo, puerta de arquitectura, CI | Que lo nuevo cumpla desde el primer commit |
| 4 | **Rodajas**: una pantalla o caso de uso por commit: dominio + puertos + adaptadores + ViewModel + vista fina + composición | El grueso: `E*`, `C*`, `K*` |
| 5 | **Transversales**: `C8` timeouts y cancelación, `A3` límites, `O3` errores tipados, `O4` configuración por tipo de compilación que falla cerrada, `O2` Logger | Cada una, un commit |
| 6 | **Cambios de contrato** (esquema URL, formato de fichero, claves almacenadas, protocolo, componentes exportados que usa otra app) | Solo con aprobación y migración |
| 7 | **Cambio de stack** (`X1`: `AsyncTask`/hilos ⇒ corrutinas, XML ⇒ Compose, Java ⇒ Kotlin) | **Opcional y aparte**: no es requisito de la entrega. Si no entra, queda como decisión pendiente (p. ej. `minSdk`) |
| 8 | **Cierre**: nueva auditoría, OpenSpec del contrato conservado, verificación completa | **Se hace antes de gastar nada en el paso 7**: sin él no hay entrega |

**Los pasos 3 y 4 no son opcionales:** sin módulos `:core`/`:infrastructure`/`:features`, ViewModels y puerta de arquitectura (o su equivalente en el proyecto) la entrega es **parcial** y se dice en la primera línea. Un commit agrupa **un solo ID**: `S4+S5` o `K2+K3+C8+E4` en un commit incumple la regla (se secuencian, cada uno con su test). `minSdk` manda: no uses APIs más nuevas (p. ej. `java.nio.file` con `minSdk` 24) sin comprobar `lint` (`NewApi`).

**Prioridad de entrega:** los pasos 1–5 y el cierre (8) van antes que cualquier parte del 7. Si queda poco margen, recorta el 7, nunca el 8. Los commits usan **IDs del catálogo** (`rework(E2): …`), no etiquetas propias.

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*` y `K*` crítico: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S3): …`**. **Un commit = un ID**, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. Qué suele pedir cada uno:

- `S3`: el token pasa a Keystore (clave AES-GCM no exportable); **migración única**: al arrancar, si existe en `SharedPreferences`, se cifra, se borra el valor en claro y se registra sin imprimirlo. Cerrar sesión borra el cifrado.
- `S4`: quitar la clave del código y de `assets`/configuración versionados; plantilla `*.example`; **rotación como acción del propietario** (sigue en el historial; no reescribas la historia).
- `S5`: fuera `Log`/`println` de secretos y contenido; un `Logger` que no los admite.
- `S6`: consultas con parámetros `?` (o Room); WebView sin JS ni puente salvo contenido propio y `// justified:`.
- `S7`: JSON versionado en lugar de `ObjectInputStream`; el fichero antiguo se migra una vez o se ignora con aviso, **nunca se sigue cargando con `ObjectInputStream`**.
- `S8`: `usesCleartextTraffic=false`, `network_security_config` sin excepciones salvo el host de desarrollo en `debug`, `https://`, y el `TrustManager`/`HostnameVerifier` por defecto. Si el servidor real solo habla `http`, es **decisión pendiente del propietario**.
- `S9`: `filesDir` privado y atómico, `allowBackup=false` o reglas de exclusión; lo existente se migra al arrancar.
- `S1`: solo `MainActivity` exportada (el resto `exported=false` o con permiso de firma); analizador de enlaces con lista blanca y **confirmación** antes de cualquier acción destructiva, y sesión requerida. Si cambia qué enlaces o intents funcionan, es contrato.
- `K3`: la actualización de UI pasa al hilo principal (`withContext(Dispatchers.Main)` o `StateFlow` + `collectAsStateWithLifecycle`).
- `K2`/`K1` críticos: quitar la referencia estática a `Activity`/`Context` (usar `applicationContext`), desregistrar callbacks, `GlobalScope` ⇒ `lifecycleScope`/`viewModelScope`; serializar el estado compartido con un `Mutex` **como parche mínimo** hasta que la rodaja lo reemplace.

**Cambian comportamiento a propósito:** antes de empezar, escribe la lista «qué dejará de funcionar» y entrégala en el resumen. Un secreto que estuvo en git está comprometido: se rota (acción del propietario).

**`SharedPreferences` heredado:** las credenciales van a Keystore (S3). Una **preferencia de UI no sensible** (orden, tema) puede quedarse: la puerta la admite con un comentario `// justified: <preferencia no sensible>`. No cambies su almacenamiento sin aprobación (es una clave ya desplegada).

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests que fijan **lo que hace hoy** (JVM, solo lo no visual), con fakes, MockWebServer y directorios temporales. No borres ni reescribas los tests existentes. **Cambiar el cableado de un test para inyectar dependencias (la línea que construye el objeto) no es reescribirlo**: se hace sin pedir permiso siempre que las aserciones no cambien. Si una Activity solo es probable instanciándola entera, la primera costura es extraer la lógica a una función pura o a un tipo con una interfaz para el acceso a red/disco.

### Paso 3: andamiaje

**Mover código entre módulos (p. ej. `DataManager` o un almacén de `:app` a `:infrastructure`) detrás de un puerto no es un cambio de contrato**: es la rodaja misma. Se hace y no se pregunta qué rodaja va primero (empieza por la más simple o la de más riesgo cubierta por tests y sigue hasta terminar todas).

`settings.gradle.kts` con `:core` (Kotlin/JVM puro), `:infrastructure`, `:features` y `tools/architecture-gate` copiado del esqueleto, con el legado como **excepción explícita y decreciente** (lista de ficheros que cada rodaja reduce), catálogo de versiones, `verify` en el build raíz y un workflow de CI. **Comprueba que la puerta dispara plantando una violación en un fichero nuevo.** El código heredado sigue en `:app` hasta que migre.

### Paso 4: una rodaja

Elige una pantalla (primero la más simple o la de mayor riesgo cubierta por tests). En este orden, cada pieza con su test:

1. `:core`: tipos inmutables, errores tipados, la regla pura (sin reloj ni ids propios) y el **puerto** como interfaz que ya existía implícitamente en el código.
2. `:core`: el caso de uso (con la comprobación de sesión/permisos dentro).
3. `:infrastructure`: **mantén la tecnología actual** detrás del puerto (si era `HttpURLConnection`, el adaptador lo envuelve con `suspendCancellableCoroutine`; el cambio a OkHttp o corrutinas completas es el paso 7).
4. `:features`: ViewModel con `StateFlow` y la vista; la Activity antigua se convierte en un **envoltorio fino** con la misma navegación y los mismos intents.
5. Composición en `Composition.kt`; el `object` que ya no usa nadie se borra.
6. Pasan los tests del paso 2.

**Cómo cortar por pantalla aunque los `object` compartan estado (obligatorio, no «un cutover por capas»):**

1. **Primero un commit de adaptadores compartidos** (`rework(C6): …`): el cliente HTTP, el almacén de ficheros y el de credenciales detrás de sus puertos, en `:infrastructure`, con sus tests. Sin pantallas.
2. **El `object` heredado pasa a ser una fachada fina** que delega en esos adaptadores/casos de uso (`NetworkManager.fetch()` llama al adaptador nuevo). Así lo viejo y lo nuevo comparten **una sola fuente de verdad** y cada pantalla puede migrar sola, sin puentes dobles.
3. **Una pantalla por commit**: caso de uso + ViewModel + Activity fina + su test; la pantalla antigua deja de usar el `object`. Orden: de la más simple a la de más riesgo cubierta por tests.
4. **El último commit de rodajas borra la fachada** cuando nada la usa (`rework(E3): …`).
5. Cada commit compila y pasa los tests (§2). Si una rodaja exige tocar dos pantallas a la vez, **divide**: lo compartido va a su propio commit anterior.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola pantalla o caso de uso** más sus adaptadores y tests.
**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola pantalla o caso de uso** más sus adaptadores y tests. Si aparecen dos, divídelo. **Los transversales del paso 5 también son un commit por ID** aunque toquen el mismo fichero.

### Paso 5: transversales

`C8`: timeouts explícitos y corrutina cancelable atada a la vida de la pantalla. `A3`: límites de tamaño y paginación. `O3`: errores tipados, mensajes estables al usuario (string resources), detalle al `Logger`. `O4`: URL base y flags por `buildConfigField`, falla cerrada. Cada una, un commit y su test.

### Pasos 6 y 7: contrato y stack

Esquema URL, formato del fichero local, claves de `SharedPreferences`/Keystore ya desplegadas, forma del JSON con el backend, componentes exportados: **contrato**. Propón una transición (leer ambos formatos una versión) y pide aprobación. Pasar a Compose o a corrutinas se hace **pantalla por pantalla**, sin mezclar con una refactorización. No retires una pantalla ni un enlace por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → compila sin avisos nuevos + tests + lint + puerta → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** y explica por qué.

**Cada commit compila y pasa los tests en un clon limpio.** **Comprobación obligatoria antes de entregar:** recorre todos los commits y entrega la lista; si alguno está en rojo, **arréglalo reconstruyendo la rama** (`git rebase --exec`), no lo dejes «corregido en el siguiente commit». **Reescribir tu propia rama de trabajo no requiere permiso** (no es historia compartida): hazlo; no entregues un commit rojo «pendiente de tu visto bueno».

**Autoverificación**, en una copia o worktree: `for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && <build y tests> || echo "ROJO $c"; done`. Compara también la superficie externa antes y después (enlaces, claves, formato de fichero, rutas del backend, manifiesto): debe coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, sin interacción, **no hagas el cambio**: anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: cambiar el esquema URL o los enlaces aceptados, los componentes exportados que otra app pueda usar, el formato del fichero local, las claves almacenadas o el protocolo con el backend; pasar el servidor de `http` a `https` si el backend no lo soporta; retirar una pantalla; subir `minSdk`/`targetSdk`; añadir una dependencia de terceros.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (la skill `kotlin-android-audit` completa sobre el estado final; no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) y la tabla de recuentos por severidad **antes → después**. Un hallazgo cuyo arreglo no pudiste ejecutar se cuenta como **sin verificar**, no como resuelto.

**Si no llegaste a ejecutar la auditoría completa, la entrega no está terminada**: dilo en la primera línea del resumen.

Resumen con: pasos (ID ⇒ commit), **cambios de comportamiento**, decisiones pendientes, **acciones del propietario** (rotar secretos, keystores), la tabla antes/después y lo que no se hizo.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido pasarlo todo a Compose con la plantilla» | Pierde comportamiento y tests. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual |
| «Pongo `@Synchronized` en todo y ya está» | Es parche: K1/K2 se resuelven quitando el estado compartido |
| «Cambio a corrutinas de paso» | Es el paso 7 |
| «`WeakReference` en el `object`» | Mejor no guardar la Activity; `weak` solo donde sea inevitable, con test de fuga |
| «El token ya está cifrado, listo» | Falta la migración desde `SharedPreferences` y el borrado al cerrar sesión |
| «La clave ya no está en el código» | Está en el historial: se rota. Acción del propietario |
| «Permito `http` solo para este dominio» | Decisión del propietario, en `debug` y justificada |
| «Todo por módulos en un commit y luego pulo» | `git show --stat` con varias pantallas se divide |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
