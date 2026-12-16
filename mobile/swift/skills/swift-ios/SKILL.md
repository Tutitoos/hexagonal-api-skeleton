---
name: swift-ios
description: "Use when creating, extending or reviewing an iOS app in Swift/SwiftUI (new project, new feature or screen, view model, use case, remote API client, local persistence, Keychain/credentials, deep links, configuration per environment, logging, accessibility, tests, Swift 6 concurrency, architecture gate) that must keep pure domain logic apart from UIKit/SwiftUI and infrastructure, fail closed on configuration and TLS, and be testable without a simulator."
---

# App iOS en Swift (`swift-ios`)

Convención del equipo para apps iOS en Swift 6 con SwiftUI. Mantiene el dominio **puro y testeable sin simulador**, la infraestructura intercambiable y la UI fina. Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `mobile/swift` (app de tareas offline-first con sincronización remota, de ejemplo). Esta skill vive en ese repo (`mobile/swift/skills/swift-ios/SKILL.md`). Para leer los patrones: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/mobile/swift`.

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/mobile/swift <nombre>`, `rm -rf skills testdata`, `git init`, renombrar módulos/app/bundle id y el dominio, `make verify`.
**Código nuevo en un proyecto existente:** lee primero el patrón equivalente del esqueleto y repítelo. Si el repo ya tiene su propio patrón, manda el del repo.
**App existente que no sigue esto (UIKit heredado, singletons, view controllers enormes):** `swift-ios-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `swift-ios-rework` la adapta por rodajas sin reescribir. Nunca copies el esqueleto encima de una app viva. Si `skill://swift-ios-audit` o `skill://swift-ios-rework` no resuelven, léelas por ruta: `~/.omp/agent/skills/swift-ios-<audit|rework>/SKILL.md`. No audites «a mano» ignorándolas.

Para cualquier duda del lenguaje (concurrencia, `Sendable`, `some`/`any`, Swift Testing) usa también la skill `write-swift`; esta skill **no la repite** y fija las decisiones de arquitectura.

**Stack fijo (no ofrecer alternativas):** Swift 6 (modo de lenguaje 6, **cero avisos**) · SwiftUI + `@Observable` · SwiftPM con módulos locales y `xcodegen` para el target de la app · Swift Testing (`@Test`, `#expect`) · `URLSession` (sin Alamofire) · Keychain (`Security`) para credenciales · `os.Logger` · `Codable` · xcconfig por entorno. Sin CocoaPods ni Carthage. Sin dependencias de terceros salvo necesidad demostrada (y fijadas con versión exacta en `Package.resolved` commiteado).
**Tests (obligatorio):** todo cambio es **test primero**; no está terminado sin `make verify` en verde (compilación, `swift test`, puerta de arquitectura, la app compila para iOS). Un test que no puede fallar no cuenta.
**Principio:** el dominio no sabe de UIKit, SwiftUI, red ni disco. Lo hace cumplir `ArchitectureGate` (Foundation, sin dependencias) con un test por regla.

## 1. Estructura

```
Package.swift   Makefile   project.yml   Config/*.xcconfig   README.md   openspec/
Sources/
  Core/              PURO: entidades, errores tipados, casos de uso, puertos (protocols). Solo Foundation
  Infrastructure/    adaptadores: URLSession, Keychain, ficheros, reloj, ids, os.Logger
  Features/          SwiftUI + @Observable view models. Depende de Core, nunca de Infrastructure
  ArchitectureGate/  ejecutable con las reglas de dependencias
App/                 @main, Composition.swift (raíz de composición), Info.plist, assets
Tests/               CoreTests, InfrastructureTests, FeaturesTests, ArchitectureGateTests
```

Prohibido: carpetas o ficheros `Utils/ Helpers/ Common/ Manager/ Managers/`, `*Manager.swift` con estado global, y view controllers o vistas de cientos de líneas. Cada módulo es un target de SwiftPM: la dirección de dependencias la comprueba **el compilador** (un `import` indebido no enlaza) y la puerta lo comprueba también en texto.

## 2. Qué es obligatorio y qué depende

**Siempre:** capas y dirección de dependencias, puertos declarados por quien los consume, composición en un único sitio, configuración que falla cerrada, TLS verificado, credenciales en Keychain, concurrencia Swift 6 sin avisos, logs con `Logger` y privacidad, tests por capa, `make verify` en verde.

| Pieza | Solo si… |
|---|---|
| Almacén local (`TodoStore`) | la app funciona sin conexión o cachea. Una app solo-lectura de red no lo necesita |
| Sincronización remota | hay backend propio. Con un único endpoint público de solo lectura basta un puerto de consulta |
| Keychain | hay credenciales o tokens. Nunca `UserDefaults` |
| Deep links | la app registra esquema o universal links (§5) |
| OpenSpec | el contrato (formatos de enlace, errores, configuración, protocolo con el backend) lo consume otro equipo (§9) |

## 3. Dominio y aplicación (`Core`)

- **Solo Foundation.** Sin SwiftUI, UIKit, `Security`, `os`, `Combine`, ni `Infrastructure`.
- **`struct`/`enum` con `let` por defecto**; `Sendable` por valor. Un `enum` de estado en vez de varios opcionales. Estados ilegales irrepresentables (inicializador que valida y lanza).
- **Errores tipados** (enum con asociados y un `code` estable); `throws` para lo recuperable, `precondition` solo para bugs de programación. Sin `try!`, `as!` ni `!` salvo invariante que cabe en un comentario de una línea (p. ej. un literal de URL constante).
- **Reloj e ids inyectados** (`Clock`, `IDGenerator`). Prohibido `Date()`, `Date.now`, `UUID()`, `.random`, `DispatchQueue`, `print` en `Core`.
- **Puertos = `protocol`** declarados en `Core` por el caso de uso que los consume (`TodoStore`, `RemoteTodos`, `CredentialStore`).
- **CQRS:** los comandos (`AddTodo`, `CompleteTodo`) devuelven solo el id o lanzan; las consultas (`ListTodos`) devuelven modelos de lectura. La **comprobación de quién puede hacer qué** va en el caso de uso (p. ej. `SyncTodos` exige una credencial y falla cerrado con un error tipado), nunca solo en la vista.
- **Idempotencia:** una sincronización repetida no duplica ni pierde datos; un fallo remoto no deja el almacén a medias.

## 4. Infraestructura

- **Cliente HTTP (`URLSession`):** sesión `ephemeral`, **timeouts explícitos** (`timeoutIntervalForRequest`/`Resource`), HTTPS obligatorio salvo opt-in explícito de depuración, **sin seguir redirecciones** (delegate), token **solo** en `Authorization`, tamaño de respuesta acotado, DTOs `Codable` **separados** del dominio, los errores mapean a errores de dominio **sin URL, cabeceras ni cuerpo**. Cancelación cooperativa (`Task` cancelada ⇒ petición cancelada). Jamás un delegado que confíe en cualquier certificado.
- **Keychain:** `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` (o más estricto), `kSecClassGenericPassword`, borrado en el cierre de sesión. Detrás del puerto `CredentialStore` (se prueba con un fake).
- **Ficheros:** escritura **atómica**, protección de datos (`.completeUntilFirstUserAuthentication` o más), formato JSON **versionado**, tamaño acotado, fichero corrupto ⇒ error tipado (no crash). Fuera de `Documents` si no debe ser visible al usuario; excluir de copias si procede.
- **Archivado:** `Codable`/JSON. Si hace falta `NSCoding`, solo con `NSSecureCoding` y `unarchivedObject(ofClasses:from:)`; nunca `unarchiveObject(with:)`.
- **Logging:** `Logger(subsystem:category:)`; interpolaciones privadas por defecto, `privacy: .public` solo para lo que no es personal; nunca tokens, contraseñas ni contenido del usuario; ids de correlación.

## 5. Seguridad (lo que más se rompe en apps)

| Regla | Detalle |
|---|---|
| Sin secretos en el bundle ni en el repo | Ninguna clave de API en código, `plist` o xcconfig versionados. Las credenciales de usuario vienen del login y viven en Keychain; las claves de terceros, si existen, van por backend |
| Credenciales solo en Keychain | Nunca `UserDefaults`, ficheros ni `Info.plist`. Se borran al cerrar sesión. `UserDefaults` solo para preferencias de UI no sensibles, con `// justified:` (la puerta lo exige) |
| ATS intacto | Sin `NSAllowsArbitraryLoads`; excepciones por dominio, justificadas y solo en Debug |
| TLS verificado | Sin `URLSessionDelegate` que acepte cualquier `serverTrust`; si se hace pinning, con un plan de rotación |
| Deep links = entrada hostil | Un analizador **puro** en `Core` con lista blanca de host y ruta; cualquier acción destructiva exige confirmación y sesión; nunca reenvía URLs sin validar a un `WKWebView` ni a la red |
| Datos en reposo | Protección de ficheros; sin `print`/`NSLog`; sin datos sensibles en capturas o en el portapapeles |
| Errores hacia el usuario | Mensaje propio y estable; el detalle técnico va al `Logger` privado, no al `UIAlertController` |
| Dependencias | Versión exacta en `Package.resolved` commiteado |

## 6. Concurrencia (Swift 6)

- Modo de lenguaje 6, **cero avisos** (`-warnings-as-errors` en CI). `Features` con aislamiento por defecto en `MainActor` (`.defaultIsolation(MainActor.self)`); `Core` e `Infrastructure` `nonisolated`.
- `async`/`await` y `actor` para estado compartido (p. ej. el almacén de ficheros). **Sin `DispatchQueue`, sin `Task.detached`**, sin `@unchecked Sendable` ni `nonisolated(unsafe)` sin un comentario `// justified:` en la misma línea o en la anterior.
- La UI se actualiza en el actor principal por construcción (view models `@MainActor`); no hay `DispatchQueue.main.async`.
- Cancelación: la vista lanza `Task`s dentro de `.task {}` (se cancelan solas al desaparecer); los casos de uso comprueban `Task.checkCancellation()` antes del trabajo caro.
- Sin ciclos de retención: nada de cierres almacenados que capturan `self` fuerte; con `async`/`await` casi no aparecen. Si un cierre se guarda, `[weak self]` y un test de desasignación.

## 7. Tests (Swift Testing)

| Capa | Cómo |
|---|---|
| Core | tablas parametrizadas de validación; casos de uso con fakes; idempotencia de la sincronización; falla cerrado sin credencial; el analizador de deep links con entradas hostiles |
| Infrastructure | `URLProtocol` de prueba: timeouts configurados, sin redirecciones, token nunca en URL ni errores, HTTPS obligatorio, respuesta acotada; ficheros: escritura atómica, fichero corrupto, versión de esquema |
| Features | view models con fakes (sin renderizar SwiftUI); estados de carga/error/vacío |
| Puerta | violaciones plantadas por regla + meta-test de que cada regla dispara |

**Cómo se trabaja:** primero el test que falla por la razón correcta. Deterministas: sin red real, sin reloj real, directorios temporales. Tests de UI (`XCUIApplication`) solo para el flujo crítico, con XCTest. Dobles únicamente en los puertos.

## 8. Operación y configuración

- **Configuración por entorno con xcconfig**; la URL base viene de un build setting, **no** de una constante dispersa. **Falla cerrada:** si falta o no es `https` fuera de un override solo-Debug, la app muestra una pantalla de error de configuración, no arranca contra algo inseguro.
- **Un único punto de composición** (`App/Composition.swift`) lee la configuración y construye adaptadores; ningún otro lo hace. Sin singletons (`.shared` propios) ni estado global mutable.
- **Accesibilidad:** etiquetas en controles sin texto, Dynamic Type, contraste; sin información solo por color.
- **Límites conocidos** como `shortcut: <límite>, <cuándo mejorar>` junto al código y en «Known limits» del README.

## 9. Contrato y comprobaciones

`openspec/specs/<capacidad>/spec.md` describe comportamiento observable (reglas de tareas, protocolo de sincronización, enlaces profundos, configuración). Flujo: delta → `npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive` → implementar con test primero → archivar. Cambiar el protocolo con el backend, el formato de enlace o el esquema del fichero local es cambio de contrato.

**Checklist de un cambio:** 1. test que falla · 2. dominio (tipo + regla) · 3. puerto si hay E/S nueva · 4. caso de uso · 5. adaptador (límites, errores sin detalle) · 6. view model + vista fina · 7. composición en `Composition.swift` · 8. configuración nueva en xcconfig + documentada · 9. delta OpenSpec si cambia el contrato · 10. `make verify`.

## 10. Errores frecuentes

| Error | Corrección |
|---|---|
| `NotesViewController` que llama a la red, parsea, guarda y pinta | Caso de uso en `Core`, adaptador en `Infrastructure`, vista fina |
| `NetworkManager.shared` / `DataManager.shared` | Puertos inyectados desde `Composition` |
| `UserDefaults` para el token | Keychain tras `CredentialStore` |
| Clave de API en código o `plist` | Fuera del bundle; el backend la guarda |
| `NSAllowsArbitraryLoads`, `http://`, `serverTrust` aceptado a ciegas | ATS intacto, HTTPS, validación por defecto |
| `print(token)` / `NSLog` de datos del usuario | `Logger` con privacidad |
| `try!`, `as!`, `!` en datos reales | Errores tipados y `guard` |
| `Date()`/`UUID()` dentro de una regla | `Clock`/`IDGenerator` |
| `URLSession.shared` sin timeouts, sin cancelación | Sesión propia con timeouts y `Task` cancelable |
| Mostrar `error.localizedDescription` o el cuerpo del servidor | Mensaje estable; detalle al `Logger` |
| `DispatchQueue.global` + arrays compartidos | `actor`; sin colas manuales |
| Actualizar la UI desde el completion handler | `@MainActor` por diseño |
| Cierre guardado en un singleton que captura `self` | Sin singletons; `[weak self]` y test de desasignación si es inevitable |
| `NSKeyedUnarchiver.unarchiveObject(with:)` | `Codable` o `NSSecureCoding` con clases permitidas |
| Ficheros de notas sin protección en `Documents` | Protección de datos, atómicos, fuera del alcance del usuario |
| Deep link que borra o edita sin validar | Analizador puro con lista blanca + confirmación + sesión |
| `@unchecked Sendable` «para que compile» | Dejar de compartir; si no, comentario `// justified:` |
| Cambiar el esquema local o el protocolo «de paso» | Contrato: delta OpenSpec y migración |

## 11. Gotchas verificados

Ver «Gotchas» del `README.md` de `mobile/swift` (toolchain mínima, `swift test` en macOS frente a simulador, Keychain en el host, `xcodegen` y el proyecto generado fuera de git).

## Fuentes

Los gemelos del mismo repo (`api/*`, `worker/go`, `frontend/ts`, `scripts/python`): mismas ideas (falla cerrada, puerta de arquitectura con violaciones plantadas, errores con código estable, idempotencia) aplicadas a un cliente móvil.
