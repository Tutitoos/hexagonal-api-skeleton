---
name: kotlin-android-audit
description: "Use when asked to audit, review, validate or measure how much an existing Android app in Kotlin/Java (Views or Compose; one not created from the template) follows the kotlin-android conventions: layering, singletons, god Activities, null-assertions, SharedPreferences vs Keystore, cleartext/TLS, exported components, deep links, WebView, SQL, secrets in the APK, logging, coroutines, leaks, tests, tooling. Read-only; produces the findings report that kotlin-android-rework consumes."
---

# Auditoría de una app Android contra `kotlin-android`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`kotlin-android-rework`) lo consume.**

Las reglas viven en `kotlin-android`: léela antes (§1 estructura, §3 dominio y aplicación, §4 infraestructura, §5 seguridad, §6 concurrencia, §8 operación). Esta skill **no las repite**: da el método, el catálogo con IDs estables y el formato del informe.

## 1. Inventario

Ficheros `.kt`/`.java` y **líneas por fichero** (`wc -l`), módulos Gradle (`settings.gradle*`), `AndroidManifest.xml` (componentes, `exported`, intent-filters, permisos, `allowBackup`, `usesCleartextTraffic`, `networkSecurityConfig`), `res/xml/*`, `assets/`, `build.gradle*` (minSdk/targetSdk, `minifyEnabled`, dependencias y versiones), JDK y versión de AGP/Kotlin, `git ls-files` de `*.properties`, `google-services.json`, `*.jks`, `.env`. **Cuenta ficheros, líneas, pantallas (Activities/Fragments/composables raíz) y puntos de entrada (componentes exportados, deep links, receivers, servicios, workers) y escribe los totales.** Estado de partida: compila **en una copia de `/tmp`** (JDK compatible con el AGP del proyecto; `local.properties` con `sdk.dir`; `./gradlew assembleDebug testDebugUnitTest lintDebug`) y anota el resultado y los avisos tal cual. **No cambies el proyecto ni sus ajustes.**

## 2. Pase mecánico

Usa la herramienta de búsqueda; si el entorno solo deja `grep` por `bash`, agrupa los patrones en un script de `/tmp` creado con la herramienta de escritura (un hook puede bloquear expresiones regulares: pon su variable de desactivación en el **entorno** de la herramienta) y di cómo lo hiciste. Sin búsqueda, lee los ficheros enteros y etiqueta `leído`.

```text
Utils|Helper|Manager|Common en nombre de fichero o clase, ficheros > 300 líneas      E1
Activity/Fragment que llama a la red, parsea, guarda y valida                         E2 (leído)
object X { var ... }|companion object con var mutable|listas globales                  E3
!!  lateinit leído antes de iniciar  as Tipo (sin ?)  @Suppress("UNCHECKED_CAST")        E4
HttpURLConnection|SharedPreferences|File(|Room usados directamente en lógica          C6
System.currentTimeMillis()|Date()|UUID.randomUUID()|Instant.now() dentro de reglas     C7
HttpURLConnection|OkHttpClient sin timeouts; sin cancelar; GlobalScope en red          C8
e.message|e.toString()|response body en Toast/TextView/Log                             A2
readText()|readBytes()|toByteArray() sin límite; sin paginación                        A3
android:exported="true"|<intent-filter>|<data android:scheme|getIntent().data|intent.extras   S1
getSharedPreferences(...) con token|password|secret|session|key                         S3
claves/contraseñas/tokens literales, assets/*.properties, google-services.json          S4
Log.|println(|printStackTrace( con datos del usuario o credenciales                     S5
rawQuery(|execSQL( con concatenación|"$"; WebView setJavaScriptEnabled(true)|addJavascriptInterface   S6
ObjectInputStream|ObjectOutputStream|Serializable usado como formato de fichero         S7
usesCleartextTraffic="true"|cleartextTrafficPermitted="true"|http://|X509TrustManager vacío|HostnameVerifier { _, _ -> true }   S8
MODE_WORLD_READABLE|setReadable(true, false)|getExternalFilesDir|getExternalStorage|allowBackup="true"   S9
Thread {|Executors.|GlobalScope.launch|AsyncTask con listas compartidas sin sincronizar K1
referencias estáticas a Activity/Context/View; listeners sin desregistrar; GlobalScope   K2
tocar vistas desde un callback/hilo sin runOnUiThread|withContext(Dispatchers.Main)    K3
Log.d/println como logging                                                             O2
catch (e: Exception) { }|runCatching { } ignorado                                       O3
constantes de configuración dispersas, URL base literal, valores por defecto inseguros O4
sin catálogo de versiones, minifyEnabled false, sin lint/CI/puerta                      O5
AsyncTask|Thread|callbacks, XML + findViewById                                         X1
```

Si el proyecto ya tiene `detekt`/`ktlint`/Android Lint o una puerta, ejecútalos **en la copia**; sus avisos son hallazgos medidos. Que no los tenga **no significa que cumpla**: manda el código. Los avisos de Android Lint (`lintDebug`) sobre manifiesto, `StrictMode` o `HardcodedText` también son evidencia **medida**.

## 3. Pase de criterio: catálogo

Recorre **cada punto de entrada** (Activity, deep link, receiver, servicio, provider, worker, notificación) preguntando qué entrada recibe, de quién, qué hace y qué pasa si se repite o llega a medias.

Con muchas pantallas (más de ~15) ordénalas por riesgo (credenciales, pagos, borrado, red, deep links, datos del usuario) y reprodúcelas por orden hasta cubrir las de mayor riesgo; las que no mires se listan por nombre en «Qué no comprobé».

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Clases `Utils/Manager/Helper`; Activities o pantallas enormes (§1) | árbol, `wc -l` | alta |
| E2 | Lógica de negocio, red, persistencia y UI en la misma clase (§3) | leer | alta |
| E3 | `object` singletons y estado global mutable (§3, §8) | patrones | media |
| E4 | `!!`, `lateinit`, `as` que revientan con datos reales (§3) | patrones, probar con una entrada | alta |
| C6 | Sin puertos: nada se puede sustituir por un fake (§3) | usos directos | media |
| C7 | Reloj o ids no deterministas en reglas (§3) | patrones | media |
| C8 | Red sin timeouts ni cancelación; las peticiones siguen tras destruir la pantalla (§4) | patrones | alta |
| A2 | Texto de error técnico o cuerpo del servidor hacia el usuario o a logs (§4, §5) | patrones, provocar un error | media; alta si filtra secretos |
| A3 | Sin límites: respuesta o fichero completo en memoria, sin paginación (§4) | patrones | media |
| S1 | Componente exportado o deep link sin validar, que edita o borra sin confirmación ni sesión (§5) | manifiesto, leer el manejador, `adb shell am start` en una copia | crítica |
| S3 | Token o contraseña en `SharedPreferences` en claro; no se borra al cerrar sesión (§5) | patrones | crítica |
| S4 | Clave o secreto en el código, `assets` o configuración versionados (§5) | patrones, `strings`/`apkanalyzer` del APK | crítica |
| S5 | Secretos o contenido del usuario en `Log`/`println`/logs (§5) | ejecutar y leer `logcat` | crítica |
| S6 | Inyección: SQL concatenado, `WebView` con JS y puente sobre URLs no validadas (§5) | patrones, probar con una entrada | crítica |
| S7 | Persistencia con `ObjectInputStream`/`Serializable` (§4, §5) | patrones | crítica |
| S8 | Tráfico en claro, `http://`, confiar en cualquier certificado (§5) | manifiesto, config de red, `TrustManager` | crítica |
| S9 | Datos del usuario legibles por otras apps o en almacenamiento externo; copia de seguridad que incluye el token (§4, §5) | patrones, manifiesto | alta; crítica si es legible por otras apps |
| K1 | Carreras de datos: colecciones compartidas entre hilos sin sincronizar (§6) | `leído` o sonda de estrés | alta |
| K2 | Fugas: referencias estáticas a Activity/Context, callbacks sin desregistrar, `GlobalScope` que sobrevive a la pantalla (§6) | sonda o `leído`; LeakCanary si existe | alta |
| K3 | Vistas tocadas desde un hilo que no es el principal (§6) | `leído`, `CalledFromWrongThreadException` reproducida | alta |
| T1 | Solo camino feliz o sin tests (§7) | tests existentes | alta |
| T2 | Tests que dependen de red, reloj o disco real (§7) | leer | media |
| O2 | `Log`/`println` como logging (§4, §8) | patrones | baja; alta si registra secretos (entonces S5) |
| O3 | Errores tragados (`catch {}`, `runCatching` ignorado) (§8) | patrones, provocar un fallo | alta |
| O4 | Configuración dispersa o insegura por defecto (§8) | patrones | media |
| O5 | Sin catálogo de versiones, R8 desactivado, sin lint, CI ni puerta de arquitectura (§1, §7) | ficheros | media |
| O6 | Sin OpenSpec del contrato (§9) | `openspec/` | baja |
| X1 | Estilo de otra época: `AsyncTask`, hilos y callbacks, XML con `findViewById` (§Stack) | patrones | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy, filtración o pérdida de datos; *alta* = cuelgue, pérdida de datos o inseguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = una pantalla o un caso de uso, L = transversal o cambia un contrato (protocolo con el backend, formato de enlace o de fichero).

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando que ejecutaste: aviso de Lint, `apkanalyzer`, `aapt2 dump`, `strings`), **reproducido** (lo ejecutaste y viste el efecto) o **leído**. Una vulnerabilidad (S1–S9) o un fallo de concurrencia **no se afirma sin reproducirlo o sin marcarlo `leído`**; `reproducido` exige haberlo ejecutado. Reproduce en **una** copia de `/tmp`: pruebas unitarias o sondas JVM pequeñas, servidor HTTP local de prueba (`python3 -m http.server`), `adb`/emulador solo si el entorno lo permite sin tocar AVDs existentes (usa `-read-only`). Nunca contra sistemas reales.

## 5. Informe (formato fijo)

```markdown
# Auditoría Android: <app> (<fecha>, commit <sha>)

## Resumen
Totales: N ficheros, N líneas, N pantallas, N puntos de entrada.
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: compila / avisos / tests / lint = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `kotlin-android-rework`
```

- **Una fila por ID del catálogo**: si aparece en varios sitios, una fila con todos los `fichero:línea`. Los recuentos cuentan filas.
- **Los recuentos del resumen se cuentan de la tabla al terminar.** Tabla primero, resumen después.
- **`Depende de`:** los `S*` y `K*` críticos se arreglan **en el sitio** y no dependen de `E*`/`C*` (`—`); solo pueden depender de otro `S*`.
- **Ya cumple** no puede estar vacío; **lo que cumple no es un hallazgo**.
- **Decisiones de producto**: cambiar el esquema URL, el formato del fichero local, el protocolo con el backend, retirar una pantalla, subir `minSdk`. Nunca las decidas tú.
- **Qué no comprobé:** pantallas no vistas (por nombre), dispositivos reales, el backend real, Play Store/firma, notificaciones push.
- Un **secreto versionado está comprometido**: dilo y pide su rotación como acción del propietario.
- Guarda el informe en `docs/kotlin-android-audit.md` solo si te lo piden; si no, es tu respuesta final.

## 6. Qué NO es hallazgo

`SharedPreferences` para preferencias no sensibles (orden, tema). Un `!!` sobre una constante demostrablemente no nula. Un `withContext(Dispatchers.Main)` correcto o un `lifecycleScope.launch` bien acotado. Un `rawQuery` con `?` y argumentos. Un `WebView` que carga un asset empaquetado con JS desactivado. Un receiver no exportado. Un GET a un recurso público estático sin credenciales (solo falta el timeout: C8 donde aplique).

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad |
| Recomendar «reescribir con la plantilla» | Ruta incremental: `kotlin-android-rework` |
| Afirmar una fuga o una carrera sin sonda ni `leído` | Sonda o etiqueta `leído` |
| Etiquetar `reproducido` lo que solo leíste | `reproducido` exige haberlo ejecutado |
| Hallazgos sin `fichero:línea` | Sin ubicación no se arregla |
| Una fila por fichero o pantalla | Una fila por ID |
| Contar como hallazgo el `!!` de una constante | Va en «No es hallazgo» |
| Olvidar el manifiesto, los receivers y los providers | Cada punto de entrada se recorre |
| Contar mal el resumen | Se cuenta de la tabla |
| Modificar el proyecto de paso (`build/`, `.gradle`, `local.properties`) | Solo lectura; `git status --ignored` al terminar |
