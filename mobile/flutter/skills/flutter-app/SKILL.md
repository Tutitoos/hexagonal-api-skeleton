---
name: flutter-app
description: "Use when creating, extending or reviewing a Flutter app in Dart (new project, new feature or screen, state holder, use case, remote API client, local persistence, credentials in Keychain/Keystore, deep links, platform manifests and Info.plist, config via dart-define, logging, accessibility, async code, tests, pub workspace packages, architecture gate) that must keep pure domain logic apart from Flutter and infrastructure, fail closed on configuration and TLS, and be testable on the Dart VM without a device."
---

# App Flutter (`flutter-app`)

Convención del equipo para apps Flutter. Mantiene el dominio **puro y testeable en la VM de Dart sin dispositivo**, la infraestructura intercambiable y los widgets finos. Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `mobile/flutter` (la misma app de tareas offline-first que `mobile/swift` y `mobile/kotlin`, para poder compararlas). Esta skill vive en ese repo (`mobile/flutter/skills/flutter-app/SKILL.md`). Para leer los patrones: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/mobile/flutter`.

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/mobile/flutter <nombre>`, `rm -rf skills testdata`, `git init`, renombrar paquete, organización y dominio, y verificar (§9).
**Código nuevo en un proyecto existente:** lee primero el patrón equivalente del esqueleto y repítelo. Si el repo ya tiene su propio patrón, manda el del repo.
**App existente que no sigue esto (`setState` por todas partes, singletons, `dynamic`):** `flutter-app-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `flutter-app-rework` la adapta por rodajas sin reescribir. Nunca copies el esqueleto encima de una app viva. Si `skill://flutter-app-audit` o `skill://flutter-app-rework` no resuelven, léelas por ruta: `~/.omp/agent/skills/flutter-app-<audit|rework>/SKILL.md`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** Flutter estable · Dart con modo estricto (`strict-casts`, `strict-inference`, `strict-raw-types`) · **workspace de pub** con paquetes `core`, `infrastructure`, `features` y la app · estado con `ChangeNotifier`/`ValueNotifier` + `ListenableBuilder` (**sin** paquete de estado ni generación de código) · `package:http` · `flutter_secure_storage` para credenciales · configuración con `--dart-define` · DI **manual** en una raíz de composición (sin get_it/Riverpod/Provider) · `flutter_test`/`test` · `flutter_lints` más reglas estrictas, `dart format`.
**Tests (obligatorio):** todo cambio es **test primero**; no está terminado sin la verificación completa (§9) en verde. Un test que no puede fallar no cuenta.
**Principio:** el dominio no sabe de Flutter, `dart:io`, red ni disco. Lo hace cumplir la puerta de arquitectura (paquete Dart propio) con un test por regla.

## 1. Estructura

```
pubspec.yaml (workspace)  analysis_options.yaml  Makefile  README.md  openspec/
packages/core/             PURO (Dart, sin flutter ni dart:io): entidades, errores tipados, casos de uso, puertos
packages/infrastructure/   adaptadores: http, almacén seguro, ficheros, reloj, ids, Logger
packages/features/         Flutter: widgets + state holders. Depende de core, nunca de infrastructure
app/                       main.dart, composition.dart (raíz de composición), android/, ios/
tool/architecture_gate/    paquete Dart con las reglas
```

Prohibido: ficheros `utils/helpers/common/manager.dart`, singletons con estado global, variables globales mutables, widgets de cientos de líneas. La dirección de dependencias la comprueba **pub** (un paquete sin la dependencia no resuelve el import) y la puerta lo comprueba también en los `pubspec.yaml`.

## 2. Qué es obligatorio y qué depende

**Siempre:** paquetes y dirección de dependencias, puertos declarados por quien los consume, composición en un único sitio, configuración que falla cerrada, TLS verificado, credenciales en almacén seguro, `dispose` de todo recurso, Logger propio sin datos sensibles, tests por capa, verificación completa en verde.

| Pieza | Solo si… |
|---|---|
| Almacén local (`TodoStore`) | la app funciona sin conexión o cachea |
| Sincronización remota | hay backend propio |
| Almacén seguro | hay credenciales o tokens. Nunca `shared_preferences` |
| Deep links | la app declara un esquema o app links (§5) |
| OpenSpec | el contrato lo consume otro equipo (§9) |

## 3. Dominio y aplicación (`core`)

- **Dart puro:** sin `package:flutter`, sin `dart:io`, sin `dart:ui`, sin `http`. Solo `dart:async`, `dart:convert`, `dart:core`, `package:meta`.
- **Clases inmutables (`final`, `@immutable`)**, `sealed` y `switch` exhaustivo para estados y errores. Estados ilegales irrepresentables (constructor/fábrica que valida y lanza un error tipado).
- **Errores tipados** (`sealed class` con `code` estable); excepciones para lo recuperable, `assert`/`StateError` solo para bugs de programación. **Sin `!` ni `as` sobre `dynamic`**; `late` solo con inicialización garantizada y comentada.
- **Reloj, ids y aleatoriedad inyectados.** Prohibido `DateTime.now()`, `Random`, `Uuid`, `print`, `dart:io` en `core`.
- **Puertos = `abstract interface class`** declarados en `core` por el caso de uso que los consume (`TodoStore`, `RemoteTodos`, `CredentialStore`, `Clock`, `IdGenerator`).
- **CQRS:** los comandos devuelven el id o `void` o lanzan; las consultas devuelven modelos de lectura. La **autorización va en el caso de uso** (`SyncTodos` exige credencial y falla cerrado), nunca solo en el widget.
- **Idempotencia:** sincronizar dos veces no duplica ni pierde datos; un fallo remoto no deja el almacén a medias.

## 4. Infraestructura

- **Cliente HTTP (`package:http`):** timeouts **explícitos** en cada llamada; HTTPS obligatorio salvo opt-in de depuración; redirecciones **no seguidas**; token **solo** en `Authorization`; respuesta acotada; DTOs con `fromJson` **separados** del dominio y con validación de tipos (nunca `as` ciego sobre `dynamic`); errores mapeados a errores de dominio **sin URL, cabeceras ni cuerpo**. Jamás `badCertificateCallback` que devuelva `true`.
- **Credenciales:** `flutter_secure_storage` (Keychain `first_unlock_this_device` en iOS, almacenamiento respaldado por Keystore en Android) tras el puerto `CredentialStore` con una costura (`KeyValueSecureStore`) para probar con un fake. Borrado en el cierre de sesión.
- **Ficheros:** directorio privado de la app, escritura **atómica** (temporal + renombrar), escrituras serializadas, JSON **versionado**, tamaño acotado, fichero corrupto ⇒ error tipado (no excepción sin capturar). Nada en almacenamiento externo.
- **Logging:** un único `Logger`; sin `print`/`debugPrint`; sin tokens, contraseñas ni contenido del usuario.

## 5. Seguridad (lo que más se rompe en apps)

| Regla | Detalle |
|---|---|
| Sin secretos en la app ni en el repo | Ninguna clave en código, `assets/*.json` ni `--dart-define` versionado. Las credenciales de usuario vienen del login y viven en el almacén seguro |
| Credenciales en almacén seguro | Nunca `shared_preferences` ni ficheros en claro. Se borran al cerrar sesión |
| Red segura por defecto | Sin `usesCleartextTraffic` en el manifiesto principal (solo en `debug`), sin `NSAllowsArbitraryLoads`, sin `badCertificateCallback` permisivo |
| Superficie exportada mínima | Solo `MainActivity` exportada; resto de componentes no exportados |
| Deep links = entrada hostil | Analizador **puro** en `core` con lista blanca de host y ruta; acciones destructivas con confirmación y sesión |
| WebView | Sin JavaScript ni canales sobre URLs no validadas; solo contenido propio empaquetado con `// justified:` |
| Datos en reposo | `allowBackup=false` o reglas que excluyan token y almacén; nada en almacenamiento externo |
| Errores hacia el usuario | Mensaje propio y estable (localizado); el detalle va al `Logger`, no al `SnackBar` |
| Dependencias | `pubspec.lock` commiteado y versiones acotadas, nunca `any` |

## 6. Concurrencia y ciclo de vida

- `async`/`await` y `Stream`; sin `Future` sin esperar (`unawaited_futures`) ni `then` encadenado a ciegas.
- **`dispose` de todo:** `TextEditingController`, `AnimationController`, `FocusNode`, `StreamSubscription`, `Timer`, listeners; los `ChangeNotifier` se liberan con su dueño.
- **`BuildContext` tras un `await`:** comprueba `context.mounted` (o `mounted` en `State`) antes de usarlo; nunca `setState` después de `dispose`.
- **Cancelación:** una operación atada a una pantalla se cancela o se ignora al salir (token de cancelación propio o comprobación de `mounted`); no hay peticiones huérfanas que llamen a la UI.
- `FutureBuilder`/`StreamBuilder` reciben un `Future`/`Stream` **creado fuera de `build`**.
- Estado compartido: un único dueño; sin listas globales mutables.

## 7. Tests

| Capa | Cómo |
|---|---|
| `core` | tablas de validación; casos de uso con fakes; idempotencia de la sincronización; falla cerrado sin credencial; analizador de deep links con entradas hostiles |
| `infrastructure` | `MockClient` o un `HttpServer` local: timeouts configurados, sin redirecciones, token nunca en URL ni errores, HTTPS obligatorio, respuesta acotada; ficheros en directorio temporal: atómica, corrupto, versión de esquema; almacén seguro con fake |
| `features` | state holders con fakes; pocos widget tests de carga/error/vacío y de `Semantics` |
| `app` | configuración que falla cerrada; humo de la composición |
| Puerta | violaciones plantadas por regla + meta-test de que cada regla dispara |

**Cómo se trabaja:** primero el test que falla por la razón correcta. Deterministas: sin red real, sin reloj real, directorios temporales, `FakeAsync`/`pumpAndSettle` en lugar de esperas reales. Dobles únicamente en los puertos.

## 8. Operación y configuración

- **Configuración con `--dart-define`**; la URL base **no** es una constante dispersa. **Falla cerrada:** si falta o no es `https` en release (`kReleaseMode`), la app muestra una pantalla de error de configuración y no arranca contra algo inseguro. El override `http` para localhost/emulador vive solo en depuración.
- **Un único punto de composición** (`app/lib/composition.dart`) lee la configuración y construye adaptadores; ningún otro lo hace. Sin DI mágica.
- **Errores no capturados:** `FlutterError.onError` y `PlatformDispatcher.onError`/`runZonedGuarded` van al `Logger`.
- **Accesibilidad:** `Semantics`/`tooltip` en controles sin texto, tamaños de texto escalables, objetivos táctiles de 48dp; textos localizados (sin cadenas fijas en widgets).
- **Límites conocidos** como `shortcut: <límite>, <cuándo mejorar>` junto al código y en «Known limits» del README.

## 9. Contrato y verificación

`openspec/specs/<capacidad>/spec.md` describe comportamiento observable (reglas de tareas, protocolo de sincronización, enlaces profundos, configuración). Flujo: delta → `npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive` → implementar con test primero → archivar. Cambiar el protocolo con el backend, el esquema URL o el formato del fichero local es cambio de contrato.

**Verificación completa:** `make verify` del esqueleto (resolución del workspace, `dart format --set-exit-if-changed`, `flutter analyze --fatal-infos`, tests de cada paquete, la puerta y `flutter build apk --debug`). Hace falta JDK 21 y el Android SDK; la build iOS (`make build-ios`) solo en macOS.

**Checklist de un cambio:** 1. test que falla · 2. dominio (tipo + regla) · 3. puerto si hay E/S nueva · 4. caso de uso · 5. adaptador (límites, errores sin detalle) · 6. state holder + widget fino · 7. composición en `composition.dart` · 8. configuración nueva en `--dart-define` + README · 9. delta OpenSpec si cambia el contrato · 10. verificación completa.

## 10. Errores frecuentes

| Error | Corrección |
|---|---|
| `NotesPage` (un `State` de 600 líneas) que llama a la red, parsea, guarda y pinta | Caso de uso en `core`, adaptador en `infrastructure`, state holder + widget fino |
| `NetworkManager.instance` / `DataManager` con estado | Puertos inyectados desde `composition.dart` |
| Token en `shared_preferences` | `flutter_secure_storage` tras `CredentialStore` |
| Clave de API en código o `assets/config.json` | Fuera de la app; el backend la guarda |
| `usesCleartextTraffic`, `NSAllowsArbitraryLoads`, `http://`, `badCertificateCallback => true` | HTTPS, red segura por defecto, validación estándar |
| `print(token)` / `debugPrint` de datos del usuario | `Logger` sin datos sensibles |
| `!`, `as` sobre `dynamic`, `late` sin garantía | Parseo validado y errores tipados |
| `DateTime.now()`/ids aleatorios en una regla | `Clock`/`IdGenerator` |
| `http.get` sin timeout ni cancelación | Cliente con timeouts y comprobación de `mounted` |
| Mostrar `e.toString()` o el cuerpo del servidor en un `SnackBar` | Mensaje estable; detalle al `Logger` |
| Controladores, suscripciones o timers sin `dispose` | `dispose` en el `State`/`ChangeNotifier` |
| `setState`/`context` tras un `await` sin `mounted` | `if (!context.mounted) return;` |
| `FutureBuilder` que relanza la petición en cada `build` | `Future` creado en `initState` o en el state holder |
| `ListView(children: todo)` con listas grandes | `ListView.builder` + paginación |
| Notas en almacenamiento externo o `allowBackup=true` con el token | Directorio privado, atómico, sin copia del token |
| Deep link que borra o edita sin validar | Analizador con lista blanca + confirmación + sesión |
| WebView con JS y canal con el token sobre URLs libres | Contenido propio y `// justified:` o sin JS |
| `// ignore:` «para que compile» | Arreglar la causa; si no, `// justified:` |
| Dependencias `any`/sin `pubspec.lock` | Versiones acotadas y lock commiteado |
| Cambiar el esquema local o el protocolo «de paso» | Contrato: delta OpenSpec y migración |

## 11. Gotchas verificados

Ver «Gotchas» del `README.md` de `mobile/flutter` (JDK 21 para Android, resolución del workspace, versiones de plugins, almacén seguro en simulador frente a pruebas unitarias).

## Fuentes

Los gemelos del mismo repo (`mobile/swift`, `mobile/kotlin`, `api/*`, `worker/go`, `frontend/ts`, `scripts/python`): mismas ideas (falla cerrada, puerta de arquitectura con violaciones plantadas, errores con código estable, idempotencia) aplicadas a un cliente Flutter.
