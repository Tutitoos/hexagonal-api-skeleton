---
name: flutter-app-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing Flutter app in Dart toward the flutter-app conventions, usually after flutter-app-audit: breaking up god widgets and singletons, moving credentials to secure storage, fixing cleartext/TLS/deep link/WebView/backup findings, adding dispose and mounted checks, introducing interfaces, pub workspace packages, tests and an architecture gate, without breaking what ships today."
---

# Refactor de una app Flutter hacia `flutter-app`

**Estrangulamiento por rodajas. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que analiza limpio, pasa los tests y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `flutter-app` (las reglas) y parte del informe de `flutter-app-audit` (IDs `E C S K O T X A`). Sin informe, **ejecuta primero la skill `flutter-app-audit` completa**: la tabla «antes» de la entrega sale de ahí. `Tutitoos/open-lintel`, carpeta `mobile/flutter`, es **referencia**: clónalo en `/tmp` y copia un patrón concreto solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/flutter-app`. Sin repositorio o con cambios sin commitear: para y pregunta. Si el entorno bloquea `git checkout`, usa `git worktree add`.
2. `git tag rework-base`. **Artefactos versionados** (`build/`, `.dart_tool/`, `Pods/`, `android/local.properties`, `*.iml`, keystores) se quitan en su propio commit con `.gitignore` (`rework(O5): …`); nunca los mezcles con otro paso. Un keystore de firma versionado está comprometido: acción del propietario.
3. **Estado de partida:** `flutter pub get`, `flutter analyze`, `flutter test` y la build de Android (JDK 21) y anota el resultado. Si ya está rojo, no es tuyo, pero no lo empeores.
4. Lista **el comportamiento externo**: `applicationId`/bundle id, esquemas URL y app links, formato de ficheros locales, claves de `shared_preferences` ya desplegadas, protocolo y rutas del backend, componentes exportados. Es contrato: no se rompe sin permiso.
5. **Nunca contra el backend real** mientras trabajas: servidor local de prueba.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: `S*`, y `A2`/`K3` si filtran o cuelgan | Lo explotable hoy no espera a la estructura |
| 2 | **Red de seguridad**: tests de caracterización | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: workspace de pub con `core`, `infrastructure`, `features`, análisis estricto, puerta de arquitectura, `Makefile`/`verify`, CI | Que lo nuevo cumpla desde el primer commit |
| 4 | **Rodajas**: una pantalla o caso de uso por commit: dominio + puertos + adaptadores + state holder + widget fino + composición | El grueso: `E*`, `C*`, `K*` |
| 5 | **Transversales**: `C8` timeouts y cancelación, `A3` límites, `O3` errores tipados, `O4` configuración por `--dart-define` que falla cerrada, `O2` Logger | Cada una, un commit |
| 6 | **Cambios de contrato** (esquema URL, formato de fichero, claves almacenadas, protocolo, componentes exportados) | Solo con aprobación y migración |
| 7 | **Cambio de stack** (`X1`: `setState`/`FutureBuilder` ⇒ state holders; otra gestión de estado) | **Opcional y aparte**: no es requisito de la entrega. Si no entra, queda como decisión pendiente |
| 8 | **Cierre**: nueva auditoría, OpenSpec del contrato conservado, verificación completa | **Se hace antes de gastar nada en el paso 7**: sin él no hay entrega |

**Los pasos 3 y 4 no son opcionales:** sin paquetes `core`/`infrastructure`/`features`, state holders y puerta de arquitectura (o su equivalente en el proyecto) la entrega es **parcial** y se dice en la primera línea. Un commit agrupa **un solo ID**: `S4+S5` o `K2+K3+C8` en un commit incumple la regla (se secuencian, cada uno con su test).

**No preguntes por lo que la escalera ya manda hacer:** el `Logger` (O2), la cancelación atada a la pantalla (C8), el workflow de CI y las rodaja por commit del paso 4 se hacen, no se consultan. Preguntar es solo para lo de §3 (contrato, `http`, retirar pantallas, dependencias nuevas). Si reestructuras en un único commit, **divídelo** (rama nueva o `git rebase -i` sobre tu rama de trabajo) hasta que cada commit compile y pase sus tests en un clon limpio.

**Prioridad de entrega:** los pasos 1–5 y el cierre (8) van antes que cualquier parte del 7. Si queda poco margen, recorta el 7, nunca el 8. Los commits usan **IDs del catálogo** (`rework(E2): …`), no etiquetas propias.

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*` y `K*` crítico: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S3): …`**. **Un commit = un ID**, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. Qué suele pedir cada uno:

- `S3`: el token pasa a `flutter_secure_storage`; **migración única**: al arrancar, si existe en `shared_preferences`, se copia al almacén seguro, se borra el valor en claro y se registra sin imprimirlo. Cerrar sesión borra el almacén seguro.
- `S4`: quitar la clave del código y de `assets` versionados; plantilla `*.example` y `--dart-define`; **rotación como acción del propietario** (sigue en el historial; no reescribas la historia).
- `S5`: fuera `print`/`debugPrint` de secretos y contenido; un `Logger` que no los admite.
- `S6`: WebView sin JavaScript ni canal salvo contenido propio y `// justified:`; solo `https` en una lista blanca.
- `S8`: quitar `usesCleartextTraffic` del manifiesto principal (déjalo en `debug`), `NSAllowsArbitraryLoads`, `https://`, y quitar `badCertificateCallback`. Si el servidor real solo habla `http`, es **decisión pendiente del propietario**.
- `S9`: directorio privado de la app y escritura atómica; `allowBackup=false` o reglas de exclusión; lo existente se migra al arrancar.
- `S1`: analizador de enlaces con lista blanca y **confirmación** antes de cualquier acción destructiva, y sesión requerida. Si cambia qué enlaces funcionan, es contrato.
- `K3`: comprobar `context.mounted`/`mounted` tras cada `await` antes de usar `context` o `setState`.
- `K2`: `dispose`/`cancel` de controladores, suscripciones, timers y listeners; quitar listeners de singletons.

**Cambian comportamiento a propósito:** antes de empezar, escribe la lista «qué dejará de funcionar» y entrégala en el resumen. Un secreto que estuvo en git está comprometido: se rota (acción del propietario).

**`shared_preferences` heredado:** las credenciales van al almacén seguro (S3). Una **preferencia de UI no sensible** (orden, tema) puede quedarse: la puerta la admite con `// justified: <preferencia no sensible>`. No cambies su almacenamiento sin aprobación (es una clave ya desplegada).

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests que fijan **lo que hace hoy** (`flutter_test`, solo lo no visual y un par de widget tests), con fakes, un servidor local o `MockClient` y directorios temporales. No borres ni reescribas los tests existentes. **Cambiar el cableado de un test para inyectar dependencias (la línea que construye el objeto) no es reescribirlo**: se hace sin pedir permiso siempre que las aserciones no cambien. Si una pantalla solo es probable instanciándola entera, la primera costura es extraer la lógica a una función pura o a un tipo con una interfaz para el acceso a red/disco.

### Paso 3: andamiaje

**Mover ficheros a `app/` y `packages/` dentro del mismo repo no es un cambio de contrato** (no cambia la raíz de git, el `applicationId` ni el comportamiento): se hace en commits propios y no se pregunta. Si la CI vive en otra ruta, se actualiza en el mismo commit.

Workspace de pub con `packages/core` (Dart puro), `packages/infrastructure`, `packages/features` y `tool/architecture_gate` copiado del esqueleto, con el legado como **excepción explícita y decreciente** (lista de ficheros que cada rodaja reduce), `analysis_options.yaml` estricto **solo para lo nuevo** (exclusiones decrecientes para el legado), `Makefile` con `verify` y un workflow de CI. **Comprueba que la puerta dispara plantando una violación en un fichero nuevo.** El código heredado sigue en la app hasta que migre.

### Paso 4: una rodaja

Elige una pantalla (primero la más simple o la de mayor riesgo cubierta por tests). En este orden, cada pieza con su test:

1. `core`: tipos inmutables, errores tipados, la regla pura (sin reloj ni ids propios) y el **puerto** como interfaz que ya existía implícitamente en el código.
2. `core`: el caso de uso (con la comprobación de sesión/permisos dentro).
3. `infrastructure`: **mantén la tecnología actual** detrás del puerto (`package:http`, etc.); cambiar de librería es el paso 7.
4. `features`: state holder y widget fino; la página antigua se convierte en un **envoltorio fino** con la misma ruta y los mismos argumentos de navegación.
5. Composición en `composition.dart`; el singleton que ya no usa nadie se borra.
6. Pasan los tests del paso 2.

**Cómo cortar por pantalla aunque los singletons compartan estado (obligatorio, no «un cutover por capas»):**

1. **Primero un commit de adaptadores compartidos** (`rework(C6): …`): el cliente HTTP, el almacén de ficheros y el de credenciales detrás de sus puertos, en `infrastructure`, con sus tests. Sin pantallas.
2. **El singleton heredado pasa a ser una fachada fina** que delega en esos adaptadores/casos de uso (`NetworkManager.instance.fetch()` llama al adaptador nuevo). Así lo viejo y lo nuevo comparten **una sola fuente de verdad** y cada pantalla puede migrar sola, sin puentes dobles.
3. **Una pantalla por commit**: caso de uso + state holder + widget fino + su test; la pantalla antigua deja de usar el singleton. Orden: de la más simple a la de más riesgo cubierta por tests.
4. **El último commit de rodajas borra la fachada** cuando nada la usa (`rework(E3): …`).
5. Cada commit compila y pasa los tests (§2). Si una rodaja exige tocar dos pantallas a la vez, **divide**: lo compartido va a su propio commit anterior.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola pantalla o caso de uso** más sus adaptadores y tests.
**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola pantalla o caso de uso** más sus adaptadores y tests. Si aparecen dos, divídelo. **Los transversales del paso 5 también son un commit por ID** aunque toquen el mismo fichero.

### Paso 5: transversales

`C8`: timeouts explícitos y cancelación atada a la vida de la pantalla. `A3`: límites de tamaño y paginación (`ListView.builder`). `O3`: errores tipados, mensajes estables al usuario (localizados), detalle al `Logger`. `O4`: URL base por `--dart-define`, falla cerrada. Cada una, un commit y su test.

### Pasos 6 y 7: contrato y stack

Esquema URL, formato del fichero local, claves ya desplegadas, forma del JSON con el backend, componentes exportados: **contrato**. Propón una transición (leer ambos formatos una versión) y pide aprobación. Cambiar la gestión de estado se hace **pantalla por pantalla**, sin mezclar con una refactorización. No retires una pantalla ni un enlace por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → analyze sin avisos nuevos + tests + formato + puerta → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** y explica por qué.

**Cada commit analiza y pasa los tests en un clon limpio.** **Comprobación obligatoria antes de entregar:** recorre todos los commits y entrega la lista; si alguno está en rojo, **arréglalo reconstruyendo la rama** (`git rebase --exec`), no lo dejes «corregido en el siguiente commit». **Reescribir tu propia rama de trabajo no requiere permiso** (no es historia compartida): hazlo; no entregues un commit rojo «pendiente de tu visto bueno».

**Autoverificación**, en una copia o worktree: `for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && flutter pub get && flutter analyze && flutter test || echo "ROJO $c"; done`. Compara también la superficie externa antes y después (enlaces, claves, formato de fichero, rutas del backend, manifiesto y plist): debe coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, sin interacción, **no hagas el cambio**: anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: cambiar el esquema URL o los enlaces aceptados, los componentes exportados, el formato del fichero local, las claves almacenadas o el protocolo con el backend; pasar el servidor de `http` a `https` si el backend no lo soporta; retirar una pantalla; subir la versión mínima de plataforma; añadir una dependencia de terceros o cambiar de gestión de estado.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (la skill `flutter-app-audit` completa sobre el estado final; no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) y la tabla de recuentos por severidad **antes → después**. Un hallazgo cuyo arreglo no pudiste ejecutar se cuenta como **sin verificar**, no como resuelto.

**Si no llegaste a ejecutar la auditoría completa, la entrega no está terminada**: dilo en la primera línea del resumen.

Resumen con: pasos (ID ⇒ commit), **cambios de comportamiento**, decisiones pendientes, **acciones del propietario** (rotar secretos, keystores), la tabla antes/después y lo que no se hizo.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido migrar todo a la plantilla» | Pierde comportamiento y tests. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual |
| «Meto un paquete de estado y listo» | Es el paso 7, aparte y con aprobación |
| «`if (mounted)` en todas partes» | Bien en K3, pero no sustituye a quitar la lógica del `State` (E2) |
| «El token ya está en el almacén seguro, listo» | Falta la migración desde `shared_preferences` y el borrado al cerrar sesión |
| «La clave ya no está en el código» | Está en el historial: se rota. Acción del propietario |
| «Permito `http` solo para este dominio» | Decisión del propietario, en `debug` y justificada |
| «`// ignore:` y compila» | Arreglar la causa; si no, `// justified:` |
| «Todo por paquetes en un commit y luego pulo» | `git show --stat` con varias pantallas se divide |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
