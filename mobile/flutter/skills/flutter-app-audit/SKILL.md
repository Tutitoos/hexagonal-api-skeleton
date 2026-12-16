---
name: flutter-app-audit
description: "Use when asked to audit, review, validate or measure how much an existing Flutter app in Dart (one not created from the template) follows the flutter-app conventions: layering, setState god widgets, singletons, null assertions and dynamic JSON, shared_preferences vs secure storage, cleartext/TLS, deep links, WebView, secrets in the bundle, logging, undisposed resources and context across async gaps, tests, analysis and tooling. Read-only; produces the findings report that flutter-app-rework consumes."
---

# Auditoría de una app Flutter contra `flutter-app`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`flutter-app-rework`) lo consume.**

Las reglas viven en `flutter-app`: léela antes (§1 estructura, §3 dominio y aplicación, §4 infraestructura, §5 seguridad, §6 concurrencia y ciclo de vida, §8 operación). Esta skill **no las repite**: da el método, el catálogo con IDs estables y el formato del informe.

## 1. Inventario

Ficheros `.dart` y **líneas por fichero** (`wc -l`), paquetes (`pubspec.yaml`, workspace), `pubspec.lock` y versiones (`any`, rangos abiertos), `analysis_options.yaml`, `android/app/src/*/AndroidManifest.xml` (componentes, `exported`, intent-filters, `allowBackup`, `usesCleartextTraffic`), `ios/Runner/Info.plist` (`CFBundleURLTypes`, ATS), `assets/`, `git ls-files` de `*.json`/`*.properties`/`*.env`/`google-services.json`/`GoogleService-Info.plist`/`*.jks`. **Cuenta ficheros, líneas, pantallas (páginas/widgets raíz) y puntos de entrada (deep links, componentes exportados, notificaciones, tareas de fondo) y escribe los totales.** Estado de partida: **en una copia de `/tmp`**, `flutter pub get`, `flutter analyze`, `flutter test`, y (si el entorno lo permite) `flutter build apk --debug` (JDK 21; el JDK por defecto puede ser demasiado nuevo para Android) y anota el resultado y los avisos tal cual. **No cambies el proyecto ni sus ajustes.**

## 2. Pase mecánico

Usa la herramienta de búsqueda; si el entorno solo deja `grep` por `bash`, agrupa los patrones en un script de `/tmp` creado con la herramienta de escritura (un hook puede bloquear expresiones regulares: pon su variable de desactivación en el **entorno** de la herramienta) y di cómo lo hiciste. Sin búsqueda, lee los ficheros enteros y etiqueta `leído`.

```text
utils|helpers|manager|common en nombre de fichero o clase, ficheros > 300 líneas        E1
State/Widget que llama a http, parsea JSON, guarda y valida                            E2 (leído)
static final instance|factory X() => _instance|variables top-level mutables|listas globales   E3
!  (sobre anulables)  as Tipo sobre dynamic  late leído antes de iniciar  dynamic          E4
http.|HttpClient|SharedPreferences|File(|DateTime.now() usados directamente en lógica   C6
DateTime.now()|Random(|Uuid( dentro de reglas                                           C7
http.get|post sin .timeout(; sin cancelar; setState tras la petición                     C8
e.toString()|e.message|response.body en SnackBar/Text/print                              A2
readAsString()|readAsBytes()|response.body sin límite; ListView(children:; sin paginación   A3
<intent-filter>|android:scheme|CFBundleURLSchemes|uni_links|app_links|onGenerateRoute con id   S1
SharedPreferences.*(token|password|secret|session|key)                                  S3
claves/contraseñas/tokens literales, assets/*.json con claves                            S4
print(|debugPrint(|log( con datos del usuario o credenciales                             S5
webview_flutter|JavascriptChannel|javaScriptMode: unrestricted|loadRequest con entrada  S6
usesCleartextTraffic="true"|NSAllowsArbitraryLoads|http://|badCertificateCallback       S8
getExternalStorage|getExternalStorageDirectory|Share.shareXFiles|allowBackup="true"      S9
TextEditingController|AnimationController|StreamSubscription|Timer.periodic sin dispose|cancel   K2
setState( o context tras await sin mounted; setState tras dispose                         K3
print( como logging                                                                      O2
catch (_) {}|catch (e) {}  vacío; .catchError((_) {})                                    O3
constantes de configuración dispersas, URL base literal, valores por defecto inseguros  O4
analysis_options sin modo estricto, sin lock, dependencias any, sin CI/puerta            O5
FutureBuilder(future: llamada() dentro de build; setState en todas partes                X1
```

Si el proyecto ya tiene reglas de análisis, `dart_code_metrics`, CI o una puerta, ejecútalos **en la copia**; sus avisos son hallazgos medidos. Que no los tenga **no significa que cumpla**: manda el código. Ejecuta además `flutter analyze` con `strict-casts/strict-inference/strict-raw-types` activados **en la copia**: los avisos son evidencia **medida** de E4.

## 3. Pase de criterio: catálogo

Recorre **cada punto de entrada** (pantalla, deep link, componente exportado, notificación) preguntando qué entrada recibe, de quién, qué hace y qué pasa si se repite o llega a medias.

Con muchas pantallas (más de ~15) ordénalas por riesgo (credenciales, pagos, borrado, red, deep links, datos del usuario) y reprodúcelas por orden hasta cubrir las de mayor riesgo; las que no mires se listan por nombre en «Qué no comprobé».

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Ficheros `utils/manager/helpers`; widgets o `State` enormes (§1) | árbol, `wc -l` | alta |
| E2 | Lógica de negocio, red, persistencia y UI en la misma clase (§3) | leer | alta |
| E3 | Singletons y estado global mutable (§3, §8) | patrones | media |
| E4 | `!`, `as` sobre `dynamic`, `late` que revientan con datos reales (§3) | patrones, avisos estrictos, probar con una entrada | alta |
| C6 | Sin puertos: nada se puede sustituir por un fake (§3) | usos directos | media |
| C7 | Reloj o ids no deterministas en reglas (§3) | patrones | media |
| C8 | Red sin timeouts ni cancelación; las peticiones siguen tras cerrar la pantalla (§4) | patrones | alta |
| A2 | Texto de error técnico o cuerpo del servidor hacia el usuario o a logs (§4, §5) | patrones, provocar un error | media; alta si filtra secretos |
| A3 | Sin límites: respuesta o fichero completo en memoria, sin paginación (§4) | patrones | media |
| S1 | Deep link o esquema sin validar, que edita o borra sin confirmación ni sesión (§5) | manifiesto, plist, leer el manejador, abrir un enlace en la copia | crítica |
| S3 | Token o contraseña en `shared_preferences`; no se borra al cerrar sesión (§5) | patrones | crítica |
| S4 | Clave o secreto en el código, `assets` o configuración versionados (§5) | patrones, `strings` del artefacto | crítica |
| S5 | Secretos o contenido del usuario en `print`/logs (§5) | ejecutar y leer la consola | crítica |
| S6 | WebView con JavaScript y canal sobre URLs no validadas (§5) | patrones, leer | crítica |
| S8 | Tráfico en claro, `http://`, ATS desactivado, confiar en cualquier certificado (§5) | manifiesto, plist, `badCertificateCallback` | crítica |
| S9 | Datos del usuario en almacenamiento externo o compartidos sin control; copia de seguridad que incluye el token (§4, §5) | patrones, manifiesto | alta; crítica si es legible por otras apps |
| K2 | Fugas: controladores, suscripciones, timers y listeners sin `dispose`/`cancel` (§6) | patrones, `leído`, sonda con widget test | alta |
| K3 | `setState`/`BuildContext` tras un `await` sin comprobar `mounted` (§6) | `leído` o sonda con widget test | alta |
| T1 | Solo camino feliz o sin tests (§7) | tests existentes | alta |
| T2 | Tests que dependen de red, reloj o disco real (§7) | leer | media |
| O2 | `print` como logging (§4, §8) | patrones | baja; alta si registra secretos (entonces S5) |
| O3 | Errores tragados (`catch (_) {}`) (§8) | patrones, provocar un fallo | alta |
| O4 | Configuración dispersa o insegura por defecto (§8) | patrones | media |
| O5 | Sin modo estricto, `pubspec.lock`, versiones acotadas, CI ni puerta de arquitectura (§1, §7) | ficheros | media |
| O6 | Sin OpenSpec del contrato (§9) | `openspec/` | baja |
| X1 | `setState` por todas partes, `FutureBuilder` que relanza la petición en `build` (§Stack) | patrones | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy, filtración o pérdida de datos; *alta* = cuelgue, pérdida de datos o inseguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = una pantalla o un caso de uso, L = transversal o cambia un contrato (protocolo con el backend, formato de enlace o de fichero).

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando que ejecutaste: aviso de `flutter analyze`, `strings`, `aapt2`, `plutil`), **reproducido** (lo ejecutaste y viste el efecto) o **leído**. Una vulnerabilidad (S1–S9) o un fallo de ciclo de vida **no se afirma sin reproducirlo o sin marcarlo `leído`**; `reproducido` exige haberlo ejecutado. Reproduce en **una** copia de `/tmp`: widget tests o tests unitarios como sondas, servidor HTTP/HTTPS local de prueba (`python3 -m http.server`), inspección del APK/IPA. Nunca contra sistemas reales y sin tocar emuladores ni dispositivos existentes.

## 5. Informe (formato fijo)

```markdown
# Auditoría Flutter: <app> (<fecha>, commit <sha>)

## Resumen
Totales: N ficheros, N líneas, N pantallas, N puntos de entrada.
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: analyze / tests / build = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `flutter-app-rework`
```

- **Una fila por ID del catálogo**: si aparece en varios sitios, una fila con todos los `fichero:línea`. Los recuentos cuentan filas.
- **Los recuentos del resumen se cuentan de la tabla al terminar.** Tabla primero, resumen después.
- **`Depende de`:** los `S*` y `K*` críticos se arreglan **en el sitio** y no dependen de `E*`/`C*` (`—`); solo pueden depender de otro `S*`.
- **Ya cumple** no puede estar vacío; **lo que cumple no es un hallazgo**.
- **Decisiones de producto**: cambiar el esquema URL, el formato del fichero local, el protocolo con el backend, retirar una pantalla, subir la versión mínima de plataforma. Nunca las decidas tú.
- **Qué no comprobé:** pantallas no vistas (por nombre), dispositivos reales, el backend real, tiendas/firma, notificaciones push.
- Un **secreto versionado está comprometido**: dilo y pide su rotación como acción del propietario.
- Guarda el informe en `docs/flutter-app-audit.md` solo si te lo piden; si no, es tu respuesta final.

## 6. Qué NO es hallazgo

`shared_preferences` para preferencias no sensibles (orden, tema). Un `!` demostrablemente seguro (sobre una variable local recién comprobada o una constante). Un controlador correctamente liberado, una comprobación de `mounted` bien hecha. Un `WebView` que carga un asset empaquetado con JS desactivado. Un GET con `package:http` a un recurso público estático HTTPS sin credenciales (solo falta el timeout: C8 donde aplique). Un componente Android no exportado.

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad |
| Recomendar «reescribir con la plantilla» | Ruta incremental: `flutter-app-rework` |
| Afirmar una fuga o un `setState` tras `dispose` sin sonda ni `leído` | Sonda o etiqueta `leído` |
| Etiquetar `reproducido` lo que solo leíste | `reproducido` exige haberlo ejecutado |
| Hallazgos sin `fichero:línea` | Sin ubicación no se arregla |
| Una fila por fichero o pantalla | Una fila por ID |
| Contar como hallazgo el `!` de una constante | Va en «No es hallazgo» |
| Olvidar `android/` e `ios/` (manifiesto, plist) | Cada punto de entrada de plataforma se recorre |
| Contar mal el resumen | Se cuenta de la tabla |
| Modificar el proyecto de paso (`build/`, `.dart_tool/`, `Pods/`, `local.properties`) | Solo lectura; `git status --ignored` al terminar |
