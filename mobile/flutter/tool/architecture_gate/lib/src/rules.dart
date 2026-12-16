import 'model.dart';
import 'scan.dart';

/// The rules. Each has a planted violation in the tests that must trip that rule and no other, and a meta-test fails
/// when a rule has none. Paths are relative to the repository root.
/// shortcut: rules are regular expressions over one line-split view per file, so they catch the spellings in this repository and not every equivalent construct; add a planted case when a new spelling appears.
abstract final class ArchitectureRules {
  static const String _justified = '// justified:';

  static bool _lib(String path) =>
      path.endsWith('.dart') && path.contains('/lib/');

  static bool _package(String path, String name) =>
      path.startsWith('packages/$name/');

  static final List<Rule> all = [
    Rule(
      id: 'core-pubspec-pure',
      message:
          'core depends on no Flutter, I/O package or workspace package: it stays pure Dart',
      applies: (path) => path == 'packages/core/pubspec.yaml',
      check: (file) => matchLines(
        file,
        RegExp(
          r'^\s+(flutter|http|flutter_secure_storage|path_provider|uuid|shared_preferences|todos_\w+):|sdk: flutter',
        ),
      ),
    ),
    Rule(
      id: 'no-path-dependencies',
      message: 'depend on workspace packages by name, not by a relative path',
      applies: (path) => path.endsWith('pubspec.yaml'),
      check: (file) => matchLines(
        file,
        RegExp(r'^\s+path:\s*(\.\.?/|/|~)'),
        skipComments: false,
      ),
    ),
    Rule(
      id: 'features-no-infrastructure',
      message:
          'features depends on core only; the composition root wires adapters in',
      applies: (path) => _package(path, 'features'),
      check: (file) =>
          matchLines(file, RegExp('todos_infrastructure'), skipComments: false),
    ),
    Rule(
      id: 'infrastructure-no-features',
      message:
          'infrastructure implements core ports and never reaches into presentation',
      applies: (path) => _package(path, 'infrastructure'),
      check: (file) =>
          matchLines(file, RegExp('todos_features'), skipComments: false),
    ),
    Rule(
      id: 'composition-root-only',
      message:
          'only app/lib/composition.dart imports infrastructure; other app files take ready-made services',
      applies: (path) =>
          path.startsWith('app/lib/') && path != 'app/lib/composition.dart',
      check: (file) =>
          matchLines(file, RegExp(r'package:todos_infrastructure/')),
    ),
    Rule(
      id: 'core-import-allow-list',
      message:
          'core imports only dart:async, dart:convert, dart:core, dart:math, package:meta and its own files',
      applies: (path) => _lib(path) && _package(path, 'core'),
      check: (file) => disallowedImports(file, const [
        'dart:async',
        'dart:convert',
        'dart:core',
        'dart:math',
        'package:meta/',
      ]),
    ),
    Rule(
      id: 'core-no-ambient-inputs',
      message:
          'core reads no clock and no random source: pass Clock and IdGenerator in',
      applies: (path) => _lib(path) && _package(path, 'core'),
      check: (file) => matchLines(
        file,
        RegExp(r'DateTime\.now\(|\bRandom\(|\bRandom\.secure\(|\bUuid\('),
      ),
    ),
    Rule(
      id: 'no-print',
      message:
          'log only through the infrastructure Logger, with static event names and never user data',
      applies: _lib,
      check: (file) => matchLines(file, RegExp(r'\b(print|debugPrint)\(')),
    ),
    Rule(
      id: 'no-dynamic-type',
      message:
          'dynamic hides a type error: use a precise type or justify with `// justified:`',
      applies: _lib,
      check: (file) =>
          matchLines(file, RegExp(r'\bdynamic\b'), justifiedBy: _justified),
    ),
    Rule(
      id: 'ignore-needs-justification',
      message:
          'a lint suppression needs a `// justified:` reason on the same or the previous line',
      applies: _lib,
      check: (file) => matchLines(
        file,
        RegExp(r'//\s*ignore(_for_file)?:'),
        skipComments: false,
        justifiedBy: _justified,
      ),
    ),
    Rule(
      id: 'no-shared-preferences',
      message:
          'SharedPreferences is plaintext: keep secrets in the keystore, or justify with `// justified:`',
      applies: _lib,
      check: (file) => matchLines(
        file,
        RegExp(r'shared_preferences|SharedPreferences'),
        justifiedBy: _justified,
      ),
    ),
    Rule(
      id: 'no-bad-certificate-callback',
      message:
          'a certificate callback that accepts everything disables TLS: use the system trust store',
      applies: _lib,
      check: (file) => matchLines(file, RegExp(r'badCertificateCallback')),
    ),
    Rule(
      id: 'no-webview-javascript',
      message:
          'JavaScript bridges widen the attack surface: remove them or justify with `// justified:`',
      applies: _lib,
      check: (file) => matchLines(
        file,
        RegExp(r'webview_flutter|addJavaScriptChannel|JavascriptChannel'),
        justifiedBy: _justified,
      ),
    ),
    Rule(
      id: 'no-cleartext-literal',
      message:
          'cleartext URLs are not allowed in lib code: the base URL comes from build configuration',
      applies: _lib,
      check: (file) => matchLines(file, RegExp('http://')),
    ),
    Rule(
      id: 'no-junk-file-names',
      message:
          'name files after what they do: utils, helpers, common and manager hide responsibilities',
      applies: _lib,
      check: (file) =>
          RegExp(
            r'(^|/)(utils|helpers?|common|manager)\.dart$',
          ).hasMatch(file.path)
          ? [1]
          : const [],
    ),
    Rule(
      id: 'no-mutable-top-level',
      message:
          'top-level mutable state is a hidden singleton: pass state in or make it final',
      applies: _lib,
      check: (file) => matchLines(file, RegExp(r'^(var|late)\s')),
    ),
    Rule(
      id: 'features-no-io',
      message:
          'features is presentation: it does no I/O, HTTP or storage itself',
      applies: (path) => _lib(path) && _package(path, 'features'),
      check: (file) => matchLines(
        file,
        RegExp(r'dart:io|package:http/|flutter_secure_storage|path_provider'),
      ),
    ),
    Rule(
      id: 'manifest-hardening',
      message:
          'the main manifest forbids backups and cleartext: debug overlays may allow the development host',
      applies: (path) =>
          RegExp(r'^app/android/app/src/main/.*\.xml$').hasMatch(path),
      check: (file) => matchLines(
        file,
        RegExp(
          r'android:allowBackup="true"|usesCleartextTraffic="true"|cleartextTrafficPermitted="true"',
        ),
        skipComments: false,
      ),
    ),
    Rule(
      id: 'manifest-exported-main-activity-only',
      message:
          'only MainActivity may be exported: other components stay private to the app',
      applies: (path) => path == 'app/android/app/src/main/AndroidManifest.xml',
      check: (file) {
        final found = <int>[];
        var exported = 0;
        final components = RegExp(r'<(service|receiver|provider)\b');
        for (final (index, line) in file.text.split('\n').indexed) {
          if (line.contains('exported="true"')) {
            exported++;
            if (exported > 1) found.add(index + 1);
          }
          if (components.hasMatch(line)) found.add(index + 1);
        }
        return found;
      },
    ),
    Rule(
      id: 'ios-no-ats-exception',
      message:
          'App Transport Security exceptions let the app reach cleartext servers: keep ATS on',
      applies: (path) => path == 'app/ios/Runner/Info.plist',
      check: (file) => matchLines(
        file,
        RegExp('NSAllowsArbitraryLoads'),
        skipComments: false,
      ),
    ),
  ];
}
