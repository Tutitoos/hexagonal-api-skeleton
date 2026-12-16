---
name: swift-ios-rework
description: "Use when asked to adapt, migrate, refactor or fix an existing iOS app in Swift/UIKit toward the swift-ios conventions, usually after swift-ios-audit: breaking up massive view controllers and singletons, moving credentials to Keychain, fixing ATS/TLS/deep link/archiving findings, removing retain cycles and data races, introducing protocols, async/await, Swift 6, tests and an architecture gate, without breaking what ships today."
---

# Refactor de una app iOS hacia `swift-ios`

**Estrangulamiento por rodajas. Nunca reescritura ni copiar el esqueleto encima. Cada paso es un commit que compila, pasa los tests y conserva el comportamiento salvo lo que el paso declara y el usuario aprobó.**

Lee `swift-ios` (las reglas) y parte del informe de `swift-ios-audit` (IDs `E C S K O T X A`). Sin informe, **ejecuta primero la skill `swift-ios-audit` completa**: la tabla «antes» de la entrega sale de ahí. `Tutitoos/open-lintel`, carpeta `mobile/swift`, es **referencia**: clónalo en `/tmp` y copia un patrón concreto solo cuando un paso lo necesite.

## 0. Antes de empezar

1. Árbol de git limpio y rama `rework/swift-ios`. Sin repositorio o con cambios sin commitear: para y pregunta. Si el entorno bloquea `git checkout`, usa `git worktree add`.
2. `git tag rework-base`. **Artefactos versionados** (`DerivedData`, `xcuserdata`, `*.xcodeproj` generado, `Pods`) se quitan en su propio commit con `.gitignore` (`rework(O5): …`); nunca los mezcles con otro paso.
3. **Estado de partida:** compila y ejecuta los tests existentes (`xcodebuild build`/`test`, destino simulador) y anota el resultado. Si ya está rojo, no es tuyo, pero no lo empeores.
4. Lista **el comportamiento externo**: esquemas URL y universal links, formato de ficheros locales, claves de `UserDefaults` y de Keychain ya desplegadas, protocolo y rutas del backend, notificaciones, `Info.plist`. Es contrato: no se rompe sin permiso.
5. **Nunca contra el backend real** mientras trabajas: servidor local de prueba.

## 1. Escalera (orden fijo)

| Paso | Qué | Por qué en este orden |
|---|---|---|
| 1 | **Frenar la hemorragia**: `S*`, y `A2`/`K3` si filtran o cuelgan | Lo explotable hoy no espera a la estructura |
| 2 | **Red de seguridad**: tests de caracterización | Sin ellos no se sabe si se rompe algo |
| 3 | **Andamiaje sin mover código**: `Package.swift` con módulos vacíos o mínimos, `project.yml`, puerta de arquitectura, `-warnings-as-errors` en lo nuevo, CI | Que lo nuevo cumpla desde el primer commit |
| 4 | **Rodajas**: una pantalla o caso de uso por commit: dominio + puertos + adaptadores + view model + vista fina + composición | El grueso: `E*`, `C*`, `K*` |
| 5 | **Transversales**: `C8` timeouts y cancelación, `A3` límites, `O3` errores tipados, `O4` configuración xcconfig que falla cerrada, `O2` Logger | Cada una, un commit |
| 6 | **Cambios de contrato** (esquema URL, formato de fichero, claves almacenadas, protocolo) | Solo con aprobación y migración |
| 7 | **Cambio de stack** (`X1`: completion handlers ⇒ async/await, UIKit ⇒ SwiftUI, Swift 5 ⇒ modo 6) | **Opcional y aparte**: no es requisito de la entrega. Si no entra, queda como decisión pendiente (p. ej. versión mínima de iOS) |
| 8 | **Cierre**: nueva auditoría, OpenSpec del contrato conservado, verificación completa | **Se hace antes de gastar nada en el paso 7**: sin él no hay entrega |

**Prioridad de entrega:** los pasos 1–5 y el cierre (8) van antes que cualquier parte del 7. Si queda poco margen, recorta el 7, nunca el 8. Los commits usan **IDs del catálogo** (`rework(E2): …`), no etiquetas propias.

### Paso 1: frenar la hemorragia (en el sitio, mínimo)

Por cada `S*` y `K*` crítico: **test que reproduce el fallo (rojo) → arreglo mínimo sin reestructurar (verde) → commit `rework(S3): …`**. **Un commit = un ID**, aunque toquen el mismo fichero; el test rojo se commitea **con** su arreglo. Qué suele pedir cada uno:

- `S3`: el token pasa a Keychain; **migración única**: al arrancar, si existe en `UserDefaults`, se copia a Keychain, se borra de `UserDefaults` y se registra sin imprimirlo. Cerrar sesión borra Keychain.
- `S4`: quitar la clave del código, `plist` y xcconfig versionados; `.gitignore` y plantilla `*.example`; **rotación como acción del propietario** (sigue en el historial; no reescribas la historia).
- `S5`: fuera `print`/`NSLog` de secretos y contenido; `Logger` con privacidad.
- `S7`: `unarchivedObject(ofClasses:from:)` con `NSSecureCoding`, o `Codable`; el fichero antiguo se migra una vez o se ignora con aviso, **nunca se sigue cargando con `unarchiveObject`**.
- `S8`: quitar `NSAllowsArbitraryLoads`, `https://`, y que el delegado use la evaluación por defecto del `serverTrust`. Si el servidor real solo habla `http`, es **decisión pendiente del propietario**, no la tomes tú.
- `S9`: atributos de protección de fichero y escritura atómica; el contenido existente se re-protege al arrancar.
- `S1`: analizador de enlaces con lista blanca y **confirmación** antes de cualquier acción destructiva, y sesión requerida. Si cambia qué enlaces funcionan, es contrato.
- `K3`: la actualización de UI pasa al actor principal (`@MainActor`/`await MainActor.run`).
- `K2`/`K1` críticos: `[weak self]` o, mejor, eliminar el cierre almacenado; serializar con un `actor` o una cola en serie **como parche mínimo** hasta que la rodaja lo reemplace.

**Cambian comportamiento a propósito:** antes de empezar, escribe la lista «qué dejará de funcionar» y entrégala en el resumen. Un secreto que estuvo en git está comprometido: se rota (acción del propietario).

**`UserDefaults` heredado:** el credencial va a Keychain (S3). Una **preferencia de UI no sensible** (orden, tema) puede quedarse en `UserDefaults`: la puerta lo admite con un comentario `// justified: <preferencia no sensible>`. No cambies su almacenamiento sin aprobación (es una clave ya desplegada).

### Paso 2: tests de caracterización

Antes de tocar una rodaja: tests que fijan **lo que hace hoy** (`XCTest` o Swift Testing; solo lo no visual), con fakes y directorios temporales. No borres ni reescribas los tests existentes. **Cambiar el cableado de un test para inyectar dependencias (la línea que construye el objeto) no es reescribirlo**: se hace sin pedir permiso siempre que las aserciones no cambien. Si un controlador solo es probable instanciándolo entero, la primera costura es extraer la lógica a una función pura o a un tipo con un `protocol` para el acceso a red/disco.

### Paso 3: andamiaje

`Package.swift` con `Core`, `Infrastructure`, `Features` (los módulos nuevos), `Tests/`, la **puerta de arquitectura** copiada del esqueleto (`ArchitectureGate`) con el legado como **excepción explícita y decreciente** (lista de ficheros que cada rodaja reduce), `Makefile` con `verify`, y un workflow de CI. **Comprueba que dispara plantando una violación en un fichero nuevo.** **Antes de commitear el andamiaje, `make verify` entero tiene que salir en verde sobre ese commit** (incluidos los tests propios de la puerta: cada regla con su caso plantado, también `layout` con la estructura real de tu repo; ajusta las rutas del caso plantado a ella). Un andamiaje con la puerta en rojo no se commitea «para arreglarlo luego»: es la red de todas las rodajas siguientes. El código heredado sigue en el target de la app hasta que migre.

### Paso 4: una rodaja

Elige una pantalla (primero la más simple o la de mayor riesgo cubierta por tests). En este orden, cada pieza con su test:

1. `Core`: tipos inmutables, errores tipados, la regla pura (sin reloj ni ids propios) y el **puerto** como `protocol` que ya existía implícitamente en el código.
2. `Core`: el caso de uso (con la comprobación de sesión/permisos dentro).
3. `Infrastructure`: **mantén la tecnología actual** detrás del puerto (si era `URLSession` con completion handlers, el adaptador los envuelve con `withCheckedThrowingContinuation`; la migración completa a async es el paso 7).
4. `Features`: view model `@Observable` y la vista; el view controller antiguo se convierte en un **envoltorio fino** (`UIHostingController` o delegando en el caso de uso) con la misma navegación.
5. Composición en `App/Composition.swift`; el singleton que ya no usa nadie se borra.
6. Pasan los tests del paso 2.

**Cómo cortar por pantalla aunque los singletons compartan estado (obligatorio, no «un commit con todas las pantallas»):**

1. **Primero un commit de adaptadores compartidos** (`rework(C6): …`): el cliente HTTP, el almacén de ficheros y el de credenciales detrás de sus puertos, en `Infrastructure`, con sus tests. Sin pantallas.
2. **El singleton heredado pasa a ser una fachada fina** que delega en esos adaptadores/casos de uso (`NetworkManager.shared.fetch()` llama al adaptador nuevo). Así lo viejo y lo nuevo comparten **una sola fuente de verdad** y cada pantalla puede migrar sola, sin puentes dobles.
3. **Una pantalla por commit** (lista, edición, sync, export, términos… cada una): caso de uso + view model + view controller fino + su test; la pantalla antigua deja de usar el singleton. Orden: de la más simple a la de más riesgo cubierta por tests.
4. **El último commit de rodajas borra la fachada** cuando nada la usa (`rework(E3): …`).
5. Cada commit compila y pasa los tests (§2). Si una rodaja exige tocar dos pantallas a la vez, **divide**: lo compartido va a su propio commit anterior.

**Tamaño de commit (comprobable):** `git show --stat` de un commit de rodaja lista **una sola pantalla o caso de uso** más sus adaptadores y tests. Si aparecen dos, divídelo. **Los transversales del paso 5 también son un commit por ID** aunque toquen el mismo fichero.

### Paso 5: transversales

`C8`: sesión con timeouts explícitos y `Task` cancelable atada a la vida de la pantalla (`.task {}`). `A3`: límites de tamaño y paginación. `O3`: errores tipados, mensajes estables al usuario, detalle al `Logger`. `O4`: URL base y flags por xcconfig, falla cerrada. Cada una, un commit y su test.

### Pasos 6 y 7: contrato y stack

Esquema URL, formato del fichero local, claves de Keychain/`UserDefaults` ya desplegadas, forma del JSON con el backend: **contrato**. Propón una transición (leer ambos formatos una versión) y pide aprobación. Pasar a modo de lenguaje Swift 6 o a async/await se hace **target por target**, sin mezclar con una refactorización. No retires una pantalla ni un enlace por decisión propia.

## 2. Bucle de cada paso

`test (rojo si cambia algo) → cambio → compila sin avisos nuevos + tests + puerta → commit rework(<ID>): … → una línea en el resumen`. Un paso no pasa de una rodaja ni de un hallazgo. Si no se puede dejar verde, **vuelve atrás** y explica por qué.

**Cada commit compila y pasa los tests en un clon limpio.** **Comprobación obligatoria antes de entregar:** recorre todos los commits y entrega la lista; si alguno está en rojo, **arréglalo reconstruyendo la rama** (`git rebase --exec`), no lo dejes «corregido en el siguiente commit». **Reescribir tu propia rama de trabajo no requiere permiso** (no es historia compartida): hazlo; no entregues un commit rojo «pendiente de tu visto bueno».

**Autoverificación**, en una copia o worktree: `for c in $(git rev-list --reverse rework-base..HEAD); do git checkout -q $c && <generar proyecto> && <compilar> && <tests> || echo "ROJO $c"; done`. Compara también la superficie externa antes y después (enlaces, claves, formato de fichero, rutas del backend): debe coincidir salvo lo aprobado.

## 3. Cuándo parar y preguntar

Pregunta (o, sin interacción, **no hagas el cambio**: anótalo como decisión pendiente y sigue con lo que no depende de él) antes de: cambiar el esquema URL o los enlaces aceptados, el formato del fichero local, las claves almacenadas o el protocolo con el backend; pasar el servidor de `http` a `https` si el backend no lo soporta; retirar una pantalla; cambiar la versión mínima de iOS; añadir una dependencia de terceros.

## 4. Entrega

**Obligatorio: nueva auditoría, ejecutada por ti en esta misma sesión** (la skill `swift-ios-audit` completa sobre el estado final; no la dejes a «otro encargo» ni esperes a otro agente: sin ella no hay entrega) y la tabla de recuentos por severidad **antes → después**. Un hallazgo cuyo arreglo no pudiste ejecutar se cuenta como **sin verificar**, no como resuelto.

**Si no llegaste a ejecutar la auditoría completa, la entrega no está terminada**: dilo en la primera línea del resumen.

Resumen con: pasos (ID ⇒ commit), **cambios de comportamiento**, decisiones pendientes, **acciones del propietario** (rotar secretos), la tabla antes/después y lo que no se hizo.

## 5. Racionalizaciones

| Pensamiento | Realidad |
|---|---|
| «Es más rápido pasarlo todo a SwiftUI con la plantilla» | Pierde comportamiento y tests. Rodajas |
| «Los tests heredados son malos, los borro» | Son la única prueba del comportamiento actual |
| «Pongo `@MainActor` en todo y ya está» | Es parche: K1/K2 se resuelven quitando el estado compartido |
| «Cambio a async/await de paso» | Es el paso 7 |
| «`[weak self]` en todos los cierres» | Mejor no guardar el cierre; `weak` solo donde sea inevitable, con test de desasignación |
| «El token ya está en Keychain, listo» | Falta la migración desde `UserDefaults` y el borrado al cerrar sesión |
| «La clave ya no está en el código» | Está en el historial: se rota. Acción del propietario |
| «Pongo `http` permitido solo para este dominio» | Decisión del propietario, en Debug y justificada |
| «Todo por capas en un commit y luego pulo» | `git show --stat` con varias pantallas se divide |
| «La auditoría final la hago mentalmente» | La tabla antes → después es parte de la entrega |
