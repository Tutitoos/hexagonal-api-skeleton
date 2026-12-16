---
name: kotlin-android
description: "Use when creating, extending or reviewing an Android app in Kotlin/Jetpack Compose (new project, new feature or screen, ViewModel, use case, remote API client, local persistence, credentials with Android Keystore, deep links, manifest and network security config, build types and config, logging, accessibility, coroutines, tests, Gradle modules, architecture gate) that must keep pure domain logic apart from Android and infrastructure, fail closed on configuration and TLS, and be testable on the JVM without an emulator."
---

# App Android en Kotlin (`kotlin-android`)

Convención del equipo para apps Android en Kotlin con Jetpack Compose. Mantiene el dominio **puro y testeable en la JVM sin emulador**, la infraestructura intercambiable y la UI fina. Hay un **esqueleto verificado**, fuente de verdad: https://github.com/Tutitoos/open-lintel, carpeta `mobile/kotlin` (la misma app de tareas offline-first que `mobile/swift`, para poder compararlas). Esta skill vive en ese repo (`mobile/kotlin/skills/kotlin-android/SKILL.md`). Para leer los patrones: `gh repo clone Tutitoos/open-lintel /tmp/open-lintel` y lee `/tmp/open-lintel/mobile/kotlin`.

**Proyecto nuevo:** `git clone --depth 1 https://github.com/Tutitoos/open-lintel /tmp/open-lintel && cp -R /tmp/open-lintel/mobile/kotlin <nombre>`, `rm -rf skills testdata`, `git init`, renombrar paquete y `applicationId`, el dominio, y verificar (§9).
**Código nuevo en un proyecto existente:** lee primero el patrón equivalente del esqueleto y repítelo. Si el repo ya tiene su propio patrón, manda el del repo.
**App existente que no sigue esto (Activities enormes, singletons `object`, `SharedPreferences` con tokens):** `kotlin-android-audit` mide cuánto se aparta (solo lectura, informe con IDs) y `kotlin-android-rework` la adapta por rodajas sin reescribir. Nunca copies el esqueleto encima de una app viva. Si `skill://kotlin-android-audit` o `skill://kotlin-android-rework` no resuelven, léelas por ruta: `~/.omp/agent/skills/kotlin-android-<audit|rework>/SKILL.md`. No audites «a mano» ignorándolas.

**Stack fijo (no ofrecer alternativas):** Kotlin (JDK toolchain 21) · Jetpack Compose + `ViewModel` con `StateFlow` · corrutinas (nada de `AsyncTask`, `Thread {}`, `GlobalScope`) · Gradle Kotlin DSL multi-módulo con catálogo de versiones y wrapper commiteado · OkHttp + `kotlinx.serialization` · Android Keystore para credenciales · DI **manual** en una raíz de composición (sin Hilt/Dagger/Koin) · JUnit + `kotlinx-coroutines-test` + MockWebServer · formateo/lint con la herramienta fijada por el esqueleto y Android Lint con avisos como errores · R8 activado en release.
**Tests (obligatorio):** todo cambio es **test primero**; no está terminado sin la verificación completa (§9) en verde. Un test que no puede fallar no cuenta.
**Principio:** el dominio no sabe de Android, Compose, red ni disco. Lo hace cumplir la puerta de arquitectura (módulo JVM propio, sin dependencias de Android) con un test por regla.

## 1. Estructura

```
settings.gradle.kts  build.gradle.kts  gradle/libs.versions.toml  gradlew  README.md  openspec/
core/             PURO (Kotlin/JVM, sin plugin Android): entidades, errores tipados, casos de uso, puertos (interfaces)
infrastructure/   Android library: OkHttp, Keystore, ficheros, reloj, ids, Logger
features/         Android library: Compose + ViewModels. Depende de :core, nunca de :infrastructure
app/              Application, MainActivity, Composition.kt (raíz de composición), manifiesto, network security config
tools/architecture-gate/   módulo JVM con las reglas
```

Prohibido: clases o ficheros `Utils/Helper(s)/Manager/Common`, `object` con estado mutable global, Activities o composables de cientos de líneas. La dirección de dependencias la comprueba **Gradle** (un módulo sin la dependencia no compila el import) y la puerta lo comprueba también en los ficheros de build.

## 2. Qué es obligatorio y qué depende

**Siempre:** módulos y dirección de dependencias, puertos declarados por quien los consume, composición en un único sitio, configuración que falla cerrada, TLS verificado, credenciales con Keystore, corrutinas estructuradas, `Logger` propio sin datos sensibles, tests por capa, verificación completa en verde.

| Pieza | Solo si… |
|---|---|
| Almacén local (`TodoStore`) | la app funciona sin conexión o cachea |
| Sincronización remota | hay backend propio |
| Keystore | hay credenciales o tokens. Nunca `SharedPreferences` en claro |
| Deep links | la app declara un esquema o `https` app links (§5) |
| OpenSpec | el contrato lo consume otro equipo (§9) |

## 3. Dominio y aplicación (`:core`)

- **Kotlin/JVM puro:** sin `android.*`, sin OkHttp. Solo `kotlin.*`, `kotlinx.coroutines` y `java.time`.
- **`data class` inmutables, `val` por defecto**; sealed para estados y errores. Estados ilegales irrepresentables (constructor/fábrica que valida y falla con un error tipado).
- **Errores tipados** (sealed con `code` estable); excepciones para lo recuperable, `require`/`check` solo para bugs de programación. **Sin `!!`**, `lateinit` solo si hay inicialización garantizada y comentada.
- **Reloj, ids y dispatchers inyectados.** Prohibido `Instant.now()`, `System.currentTimeMillis()`, `UUID.randomUUID()`, `Random`, `Dispatchers.*`, `Log`, `println` en `:core`.
- **Puertos = interfaces** declaradas en `:core` por el caso de uso que las consume (`TodoStore`, `RemoteTodos`, `CredentialStore`, `Clock`, `IdGenerator`).
- **CQRS:** los comandos devuelven el id o `Unit` o fallan; las consultas devuelven modelos de lectura. La **autorización va en el caso de uso** (`SyncTodos` exige credencial y falla cerrado), nunca solo en la UI.
- **Idempotencia:** sincronizar dos veces no duplica ni pierde datos; un fallo remoto no deja el almacén a medias.

## 4. Infraestructura

- **Cliente HTTP (OkHttp):** timeouts de conexión, lectura y de llamada **explícitos**; HTTPS obligatorio salvo opt-in de depuración; `followRedirects(false)`; token **solo** en `Authorization`; respuesta acotada; DTOs `@Serializable` **separados** del dominio; errores mapeados a errores de dominio **sin URL, cabeceras ni cuerpo**; cancelación por corrutina. Jamás un `TrustManager` o `HostnameVerifier` que acepte todo.
- **Credenciales:** clave AES-GCM en Android Keystore (no exportable) que cifra el token; el almacenamiento (DataStore o fichero privado) nunca contiene el token en claro. Borrado en el cierre de sesión. Detrás del puerto `CredentialStore`.
- **Ficheros:** almacenamiento interno privado (`filesDir`), escritura **atómica** (temporal + renombrar), un solo escritor (`Mutex`), JSON **versionado**, tamaño acotado, fichero corrupto ⇒ error tipado (no crash). Nada en almacenamiento externo.
- **Serialización:** `kotlinx.serialization`/JSON. Nunca `ObjectInputStream`/`Serializable` para persistir.
- **Logging:** un único envoltorio sobre `android.util.Log`; sin tokens, contraseñas ni contenido del usuario; nada de `println`/`printStackTrace`.

## 5. Seguridad (lo que más se rompe en apps)

| Regla | Detalle |
|---|---|
| Sin secretos en el APK ni en el repo | Ninguna clave en código, `assets`, `BuildConfig` o `strings.xml` versionados. Las credenciales de usuario vienen del login y viven cifradas con Keystore |
| Credenciales cifradas | Nunca `SharedPreferences`/ficheros en claro. Se borran al cerrar sesión |
| Red segura por defecto | `usesCleartextTraffic=false`, `network_security_config` sin `cleartextTrafficPermitted` salvo el override de **debug** para el host local; sin `TrustManager` permisivo |
| Superficie exportada mínima | Solo `MainActivity` exportada. `Service`, `Receiver`, `Provider` no exportados o con permiso de firma |
| Deep links = entrada hostil | Analizador **puro** en `:core` con lista blanca de host y ruta; acciones destructivas con confirmación y sesión; ningún `Intent` extra se usa sin validar |
| WebView | Sin `setJavaScriptEnabled(true)` ni `addJavascriptInterface` salvo contenido propio empaquetado y justificado con `// justified:`; nunca URLs sin validar |
| SQL | Consultas parametrizadas (`?`/Room), nunca concatenar |
| Datos en reposo | `allowBackup=false` o reglas que excluyan token y almacén; sin modos de fichero legibles por otras apps |
| Errores hacia el usuario | Mensaje propio y estable (string resource); el detalle va al `Logger`, no al `Toast` |
| Dependencias | Versiones fijas en el catálogo; R8 en release |

## 6. Concurrencia (corrutinas)

- Solo corrutinas estructuradas: `viewModelScope`, `lifecycleScope` y `coroutineScope`; **sin `GlobalScope`, sin `runBlocking` fuera de tests, sin `AsyncTask`, sin `Thread {}`**. Los dispatchers se inyectan (los casos de uso no los fijan).
- Estado compartido protegido por `Mutex`/confinamiento a un dispatcher o `StateFlow`; sin listas mutables globales.
- La UI se actualiza solo desde el hilo principal por construcción (`StateFlow` + `collectAsStateWithLifecycle`); no hay `runOnUiThread` manual.
- Cancelación cooperativa: no se atrapa `CancellationException` sin relanzarla; trabajo caro comprueba `ensureActive()`.
- **Sin fugas:** nada estático ni `object` retiene `Activity`, `Context` de actividad o `View`; los callbacks se desregistran; solo `applicationContext` en la infraestructura.

## 7. Tests

| Capa | Cómo |
|---|---|
| `:core` | tablas de validación; casos de uso con fakes; idempotencia de la sincronización; falla cerrado sin credencial; analizador de deep links con entradas hostiles |
| `:infrastructure` | MockWebServer: timeouts configurados, sin redirecciones, token nunca en URL ni errores, HTTPS obligatorio, respuesta acotada; ficheros en directorio temporal: escritura atómica, corrupto, versión de esquema; el Keystore real, en un test instrumentado (no corre en CI) |
| `:features` | ViewModels con fakes y `runTest`; estados de carga/error/vacío; sin renderizar Compose |
| Puerta | violaciones plantadas por regla + meta-test de que cada regla dispara |

**Cómo se trabaja:** primero el test que falla por la razón correcta. Deterministas: sin red real, sin reloj real, directorios temporales, `runTest` sin `delay` reales. Tests de UI (Compose test/Espresso) solo para el flujo crítico. Dobles únicamente en los puertos.

## 8. Operación y configuración

- **Configuración por tipo de compilación** con `buildConfigField`; la URL base **no** es una constante dispersa. **Falla cerrada:** si falta o no es `https` en release, la app muestra una pantalla de error de configuración y no arranca contra algo inseguro. El override `http` del host de desarrollo vive solo en el source set `debug`.
- **Un único punto de composición** (`app/.../Composition.kt`) lee la configuración y construye adaptadores; ningún otro lo hace. Sin DI mágica ni estado global.
- **Accesibilidad:** `contentDescription`/semántica en controles sin texto, tamaños de texto escalables, objetivos táctiles de 48dp; textos en `strings.xml` (sin cadenas fijas en composables).
- **Límites conocidos** como `shortcut: <límite>, <cuándo mejorar>` junto al código y en «Known limits» del README.

## 9. Contrato y verificación

`openspec/specs/<capacidad>/spec.md` describe comportamiento observable (reglas de tareas, protocolo de sincronización, enlaces profundos, configuración). Flujo: delta → `npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive` → implementar con test primero → archivar. Cambiar el protocolo con el backend, el esquema URL o el formato del fichero local es cambio de contrato.

**Verificación completa:** el comando que documenta el README del esqueleto (`./gradlew verify` o equivalente: tests de todos los módulos, puerta, lint, formateo, `assembleDebug`/`assembleRelease`). Hace falta JDK 21 y el Android SDK (`ANDROID_HOME`).

**Checklist de un cambio:** 1. test que falla · 2. dominio (tipo + regla) · 3. puerto si hay E/S nueva · 4. caso de uso · 5. adaptador (límites, errores sin detalle) · 6. ViewModel + composable fino · 7. composición en `Composition.kt` · 8. configuración nueva en `buildConfigField` + README · 9. delta OpenSpec si cambia el contrato · 10. verificación completa.

## 10. Errores frecuentes

| Error | Corrección |
|---|---|
| `MainActivity` que llama a la red, parsea, guarda y pinta | Caso de uso en `:core`, adaptador en `:infrastructure`, ViewModel + vista fina |
| `object NetworkManager` / `DataManager` con estado | Puertos inyectados desde `Composition` |
| Token en `SharedPreferences` | Keystore tras `CredentialStore` |
| Clave de API en código o `assets` | Fuera del APK; el backend la guarda |
| `usesCleartextTraffic=true`, `http://`, `TrustManager` permisivo | HTTPS, config de red segura, validación por defecto |
| `Log.d(token)` / `println` de datos del usuario | `Logger` sin datos sensibles |
| `!!`, `as` inseguro, `lateinit` sin garantía | Errores tipados y `?:`/`as?` |
| `System.currentTimeMillis()`/`UUID.randomUUID()` en una regla | `Clock`/`IdGenerator` |
| `HttpURLConnection` sin timeouts ni cancelación | OkHttp con timeouts y corrutina cancelable |
| Mostrar `e.message` o el cuerpo del servidor en un `Toast` | Mensaje estable; detalle al `Logger` |
| `GlobalScope.launch`, `Thread {}`, `AsyncTask` | `viewModelScope`/`lifecycleScope` |
| Listas mutables globales tocadas desde varios hilos | `Mutex`/`StateFlow` |
| Referencia estática a `Activity`/`Context` | `applicationContext`; nada estático con vistas |
| `ObjectInputStream` / `Serializable` | JSON versionado |
| Notas en almacenamiento externo o legibles por otras apps | `filesDir` privado, atómico |
| Activity/receiver exportado sin necesidad | Solo `MainActivity`; resto no exportado |
| Deep link que borra o edita sin validar | Analizador con lista blanca + confirmación + sesión |
| `rawQuery` con concatenación | Parámetros `?` o Room |
| `WebView` con JS y `addJavascriptInterface` sobre URLs libres | Contenido propio y `// justified:` o sin JS |
| `@Suppress("UNCHECKED_CAST")` «para que compile» | Tipar bien; si no, `// justified:` |
| Cambiar el esquema local o el protocolo «de paso» | Contrato: delta OpenSpec y migración |

## 11. Gotchas verificados

Ver «Gotchas» del `README.md` de `mobile/kotlin` (JDK 21 y compatibilidad AGP/Gradle, ubicación del SDK, Keystore en emulador frente a JVM).

## Fuentes

Los gemelos del mismo repo (`mobile/swift`, `api/*`, `worker/go`, `frontend/ts`, `scripts/python`): mismas ideas (falla cerrada, puerta de arquitectura con violaciones plantadas, errores con código estable, idempotencia) aplicadas a un cliente Android.
