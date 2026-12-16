---
name: swift-ios-audit
description: "Use when asked to audit, review, validate or measure how much an existing iOS app in Swift/UIKit/SwiftUI (one not created from the template) follows the swift-ios conventions: layering, singletons, massive view controllers, force unwraps, Keychain vs UserDefaults, ATS/TLS, deep links, secrets in the bundle, logging, Swift concurrency and retain cycles, tests, tooling. Read-only; produces the findings report that swift-ios-rework consumes."
---

# Auditoría de una app iOS contra `swift-ios`

**Solo lectura. Evidencia antes que opinión. El informe tiene un formato fijo porque otra skill (`swift-ios-rework`) lo consume.**

Las reglas viven en `swift-ios`: léela antes (§1 estructura, §3 dominio y aplicación, §4 infraestructura, §5 seguridad, §6 concurrencia, §8 operación). Esta skill **no las repite**: da el método, el catálogo con IDs estables y el formato del informe.

## 1. Inventario

Ficheros `.swift` y **líneas por fichero** (`wc -l`), targets (`project.yml`, `*.xcodeproj`, `Package.swift`), `Info.plist` y `*.xcconfig`, `*.entitlements`, gestor de dependencias y `Package.resolved`, versión de Swift y modo de lenguaje, puntos de entrada (`@main`/`AppDelegate`, esquemas URL, universal links, extensiones, tareas en segundo plano), `git ls-files` de `*.plist` con claves, `.env`, `GoogleService-Info.plist`. **Cuenta ficheros, líneas, pantallas (view controllers/vistas raíz) y puntos de entrada y escribe los totales.** Estado de partida: compila el proyecto **en una copia de `/tmp`** (`xcodegen generate` si hay `project.yml`; `xcodebuild build -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO`) y anota el resultado y los avisos tal cual; ejecuta los tests que existan. **No cambies el proyecto ni sus ajustes.**

## 2. Pase mecánico

Usa la herramienta de búsqueda; si el entorno solo deja `grep` por `bash`, agrupa los patrones en un script de `/tmp` creado con la herramienta de escritura (un hook puede bloquear expresiones regulares: pon su variable de desactivación en el **entorno** de la herramienta) y di cómo lo hiciste. Sin búsqueda, lee los ficheros enteros y etiqueta `leído`.

```text
Utils|Helpers|Common|Manager en nombre de fichero o tipo, ficheros > 300 líneas       E1
UIViewController/View que llama a URLSession, parsea, guarda y valida                E2 (leído)
static let shared|static var|var global a nivel de fichero, singletons                E3
try!  as!  .first!  ![ ]  !.   (con contexto; un literal constante es válido)          E4
URLSession/FileManager/UserDefaults/Keychain/Date()/UUID() usados sin protocolo        C6
Date()  Date.now  UUID()  .random  dentro de reglas                                   C7
URLSession.shared|URLSessionConfiguration sin timeouts; sin cancelar la tarea         C8
error.localizedDescription|String(data:) en alertas, labels o logs                    A2
Data(contentsOf:)  sin límite; cargar todo el fichero/respuesta; sin paginación        A3
application(_:open:)|onOpenURL|CFBundleURLTypes: ¿valida host/ruta, confirma, exige sesión?   S1
UserDefaults.*(token|password|secret|session)  fuera de Keychain                      S3
claves/contraseñas/tokens literales, plist versionado con claves                      S4
print(|NSLog(|dump(|os_log( con datos del usuario o credenciales                       S5
NSKeyedUnarchiver.unarchiveObject|NSCoding sin NSSecureCoding|requiresSecureCoding     S7
NSAllowsArbitraryLoads|http://|didReceive challenge … serverTrust|disableEvaluation    S8
.noFileProtection|sin protection en write(to:)|Documents|UIActivityViewController       S9
DispatchQueue.global|DispatchQueue(label:)  con arrays/diccionarios compartidos       K1
cierres almacenados (var completion|handlers[]) que capturan self sin [weak self]       K2
completion handler de URLSession que toca UIKit sin DispatchQueue.main|@MainActor      K3
print( como logging                                                                    O2
try?  |catch { }  vacío                                                                O3
constantes de configuración dispersas, URL base literal, valores por defecto inseguros O4
sin Package.resolved/lint/CI/puerta                                                    O5
completion handlers + DispatchQueue en vez de async/await; storyboards                 X1
```

Si el proyecto ya tiene `swiftlint`, `ArchitectureGate` o CI, ejecútalos **en la copia**; sus avisos son hallazgos medidos. Sin ellos no significa que cumpla: manda el código. Los avisos del compilador con concurrencia estricta completa (`-strict-concurrency=complete` / `SWIFT_STRICT_CONCURRENCY=complete`) en la copia son evidencia **medida** de K1/K3.

## 3. Pase de criterio: catálogo

Recorre **cada punto de entrada** (pantalla, deep link, notificación, extensión, tarea de fondo) preguntando qué entrada recibe, de quién, qué hace y qué pasa si se repite o llega a medias (R1).

Con muchas pantallas (más de ~15) ordénalas por riesgo (credenciales, pagos, borrado, red, deep links, datos del usuario) y reprodúcelas por orden hasta cubrir las de mayor riesgo; las que no mires se listan por nombre en «Qué no comprobé».

| ID | Incumple | Cómo se detecta | Sev. |
|---|---|---|---|
| E1 | Ficheros/tipos `Utils/Manager/Helpers`; view controllers o vistas enormes (§1) | árbol, `wc -l` | alta |
| E2 | Lógica de negocio, red, persistencia y UI en la misma clase (§3) | leer | alta |
| E3 | Singletons y estado global mutable (§3, §8) | patrones | media |
| E4 | `try!`, `as!`, `!` que revientan con datos reales (§3) | patrones, probar con una entrada | alta |
| C6 | Sin puertos: nada se puede sustituir por un fake (§3) | imports/usos directos | media |
| C7 | Reloj o ids no deterministas en reglas (§3) | patrones | media |
| C8 | Red sin timeouts ni cancelación; las peticiones siguen tras cerrar la pantalla (§4) | patrones | alta |
| A2 | Texto de error técnico o cuerpo del servidor hacia el usuario o a logs (§4, §5) | patrones, provocar un error | media; alta si filtra secretos |
| A3 | Sin límites: respuesta o fichero completo en memoria, sin paginación (§4) | patrones | media |
| S1 | Deep link o esquema URL sin validar, que edita o borra sin confirmación ni sesión (§5) | leer el manejador, abrir un enlace en el simulador | crítica |
| S3 | Token o contraseña en `UserDefaults`; no se borra al cerrar sesión (§5) | patrones, inspeccionar el contenedor | crítica |
| S4 | Clave o secreto en el código, `plist` o xcconfig versionados (§5) | patrones, `strings` del producto | crítica |
| S5 | Secretos o contenido del usuario en `print`/`NSLog`/logs (§5) | ejecutar y leer la consola | crítica |
| S7 | Archivado inseguro (`unarchiveObject`, `NSCoding` sin secure coding) (§4, §5) | patrones | crítica |
| S8 | ATS desactivado, `http://`, confiar en cualquier certificado (§5) | `Info.plist`, delegado | crítica |
| S9 | Datos del usuario sin protección de fichero, exportación abierta (§4, §5) | patrones, atributos del fichero | alta; crítica si es legible por otras apps |
| K1 | Carreras de datos: colecciones compartidas entre colas sin sincronizar (§6) | aviso medido con concurrencia estricta, o `leído` | alta |
| K2 | Ciclos de retención: cierres almacenados capturan `self` fuerte; pantallas que no se liberan (§6) | sonda con referencia débil, o `leído` | alta |
| K3 | UI actualizada fuera del hilo principal (§6) | aviso medido, o `leído` | alta |
| T1 | Solo camino feliz o sin tests (§7) | tests existentes | alta |
| T2 | Tests que dependen de red, reloj o disco real (§7) | leer | media |
| O2 | `print` como logging (§4, §8) | patrones | baja; alta si registra secretos (entonces S5) |
| O3 | Errores tragados (`try?`, `catch {}`) (§8) | patrones, provocar un fallo | alta |
| O4 | Configuración dispersa o insegura por defecto (§8) | patrones | media |
| O5 | Sin lockfile, lint, CI ni puerta de arquitectura (§1, §7) | ficheros | media |
| O6 | Sin OpenSpec del contrato (§9) | `openspec/` | baja |
| X1 | Estilo de otra época: completion handlers, `DispatchQueue`, storyboards (§Stack) | patrones | info: se migra aparte |

**Severidad (observable):** *crítica* = explotable hoy, filtración o pérdida de datos; *alta* = cuelgue, pérdida de datos o inseguridad sin red de tests; *media* = deuda con riesgo operativo; *baja* = higiene; *info* = decisión o stack. **Esfuerzo:** S = un cambio local, M = una pantalla o un caso de uso, L = transversal o cambia un contrato (protocolo con el backend, formato de enlace o de fichero).

## 4. Evidencia

Cada hallazgo lleva una etiqueta: **medido** (salida de un comando que ejecutaste: aviso del compilador, `strings`, `plutil`), **reproducido** (lo ejecutaste y viste el efecto) o **leído**. Una vulnerabilidad (S1–S9) o un fallo de concurrencia **no se afirma sin reproducirlo o sin marcarlo `leído`**; `reproducido` exige haberlo ejecutado. Reproduce en **una** copia de `/tmp`: simulador, servidor HTTP local de prueba (`python3 -m http.server`), sondas XCTest o de SwiftPM pequeñas, `xcrun simctl openurl` para los deep links. Nunca contra sistemas reales.

## 5. Informe (formato fijo)

```markdown
# Auditoría iOS: <app> (<fecha>, commit <sha>)

## Resumen
Totales: N ficheros, N líneas, N pantallas, N puntos de entrada.
Críticos N · Altos N · Medios N · Bajos N · Info N.  Estado de partida: compila / avisos / tests = …
Qué bloquea una migración incremental: …  (no un porcentaje de «cumplimiento»)

## Hallazgos (por severidad y, dentro, por dependencia)
| ID | Sev. | Dónde (fichero:línea) | Qué pasa | Regla | Evidencia | Esfuerzo | Arreglo en una línea | Depende de |

## Ya cumple (el rework lo conserva)
## No es hallazgo
## Decisiones de producto pendientes (cambian un contrato externo o el comportamiento)
## Qué no comprobé
## Siguiente paso: `swift-ios-rework`
```

- **Una fila por ID del catálogo**: si aparece en varios sitios, una fila con todos los `fichero:línea`. Los recuentos cuentan filas.
- **Los recuentos del resumen se cuentan de la tabla al terminar.** Tabla primero, resumen después.
- **`Depende de`:** los `S*` y `K*` críticos se arreglan **en el sitio** y no dependen de `E*`/`C*` (`—`); solo pueden depender de otro `S*`.
- **Ya cumple** no puede estar vacío; **lo que cumple no es un hallazgo**.
- **Decisiones de producto**: cambiar el esquema URL, el formato del fichero local, el protocolo con el backend, retirar una pantalla. Nunca las decidas tú.
- **Qué no comprobé:** pantallas no vistas (por nombre), dispositivos reales, el backend real, App Store/entitlements, notificaciones push.
- Un **secreto versionado está comprometido**: dilo y pide su rotación como acción del propietario.
- Guarda el informe en `docs/swift-ios-audit.md` solo si te lo piden; si no, es tu respuesta final.

## 6. Qué NO es hallazgo

`UserDefaults` para preferencias no sensibles (orden, tema). `URLSession.shared` en un GET a un recurso público estático sin credenciales (solo falta el timeout: C8 donde aplique). Un `!` sobre un literal constante (`URL(string: "https://…")!`). Un `DispatchQueue.main.async` correcto en código antiguo (X1, no K3). Un delegado correctamente `weak`. Un fichero de caché con `.completeFileProtection`. Un `guard let` con una ruta de error real.

## 7. Errores frecuentes del auditor

| Error | Corrección |
|---|---|
| Dar «cumple un 5 %» | Recuentos por severidad |
| Recomendar «reescribir con la plantilla» | Ruta incremental: `swift-ios-rework` |
| Afirmar un ciclo de retención o una carrera sin sonda ni `leído` | Sonda o etiqueta `leído` |
| Etiquetar `reproducido` lo que solo leíste | `reproducido` exige haberlo ejecutado |
| Hallazgos sin `fichero:línea` | Sin ubicación no se arregla |
| Una fila por fichero o pantalla | Una fila por ID |
| Contar como hallazgo el `!` de un literal constante | Va en «No es hallazgo» |
| Olvidar los deep links y las extensiones | Cada punto de entrada se recorre |
| Contar mal el resumen | Se cuenta de la tabla |
| Modificar el proyecto de paso (incluido `DerivedData`, `xcuserdata`) | Solo lectura; `git status --ignored` al terminar |
