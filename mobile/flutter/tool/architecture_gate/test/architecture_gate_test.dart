import 'dart:io';

import 'package:architecture_gate/architecture_gate.dart';
import 'package:test/test.dart';

/// One planted violation. It must trip its rule and no other rule.
final class PlantedCase {
  const PlantedCase(this.rule, this.files);

  final String rule;
  final List<SourceFile> files;

  @override
  String toString() => rule;
}

/// Code close to a rule that is allowed. It must produce no findings at all.
final class NearMiss {
  const NearMiss(this.name, this.files);

  final String name;
  final List<SourceFile> files;

  @override
  String toString() => name;
}

const String _coreLib = 'packages/core/lib/src';
const String _featuresLib = 'packages/features/lib/src';
const String _infraLib = 'packages/infrastructure/lib/src';
const String _manifest = 'app/android/app/src/main/AndroidManifest.xml';

final List<PlantedCase> plantedCases = [
  PlantedCase('core-pubspec-pure', [
    SourceFile(
      'packages/core/pubspec.yaml',
      'dependencies:\n  flutter:\n    sdk: flutter\n',
    ),
  ]),
  PlantedCase('no-path-dependencies', [
    SourceFile(
      'packages/features/pubspec.yaml',
      'dependencies:\n  todos_core:\n    path: ../core\n',
    ),
  ]),
  PlantedCase('features-no-infrastructure', [
    SourceFile(
      'packages/features/pubspec.yaml',
      'dependencies:\n  todos_infrastructure: ^0.1.0\n',
    ),
  ]),
  PlantedCase('infrastructure-no-features', [
    SourceFile(
      'packages/infrastructure/pubspec.yaml',
      'dependencies:\n  todos_features: ^0.1.0\n',
    ),
  ]),
  PlantedCase('composition-root-only', [
    SourceFile(
      'app/lib/screens.dart',
      "import 'package:todos_infrastructure/todos_infrastructure.dart';\n",
    ),
  ]),
  PlantedCase('core-import-allow-list', [
    SourceFile('$_coreLib/bad.dart', "import 'dart:io';\n"),
  ]),
  PlantedCase('core-no-ambient-inputs', [
    SourceFile(
      '$_coreLib/clock_leak.dart',
      'DateTime leak() => DateTime.now();\n',
    ),
  ]),
  PlantedCase('no-print', [
    SourceFile(
      '$_featuresLib/debug.dart',
      "void trace() {\n  print('opened');\n}\n",
    ),
  ]),
  PlantedCase('no-dynamic-type', [
    SourceFile('$_infraLib/loose.dart', 'dynamic loose = 1;\n'),
  ]),
  PlantedCase('ignore-needs-justification', [
    SourceFile(
      '$_featuresLib/quiet.dart',
      '// ignore: avoid_dynamic_calls\nvoid quiet() {}\n',
    ),
  ]),
  PlantedCase('no-shared-preferences', [
    SourceFile(
      '$_infraLib/prefs.dart',
      "import 'package:shared_preferences/shared_preferences.dart';\n",
    ),
  ]),
  PlantedCase('no-bad-certificate-callback', [
    SourceFile(
      '$_infraLib/tls.dart',
      'void trustAll(HttpClient client) {\n  client.badCertificateCallback = (cert, host, port) => true;\n}\n',
    ),
  ]),
  PlantedCase('no-webview-javascript', [
    SourceFile(
      '$_featuresLib/web.dart',
      "void bridge(WebViewController c) {\n  c.addJavaScriptChannel('x', onMessageReceived: (_) {});\n}\n",
    ),
  ]),
  PlantedCase('no-cleartext-literal', [
    SourceFile(
      '$_infraLib/endpoint.dart',
      "const String base = 'http://api.example.com';\n",
    ),
  ]),
  PlantedCase('no-junk-file-names', [
    SourceFile('$_infraLib/utils.dart', 'int two() => 2;\n'),
  ]),
  PlantedCase('no-mutable-top-level', [
    SourceFile('$_featuresLib/state.dart', 'var counter = 0;\n'),
  ]),
  PlantedCase('features-no-io', [
    SourceFile('$_featuresLib/net.dart', "import 'package:http/http.dart';\n"),
  ]),
  PlantedCase('manifest-hardening', [
    SourceFile(
      _manifest,
      '<manifest>\n  <application android:allowBackup="true"/>\n</manifest>\n',
    ),
  ]),
  PlantedCase('manifest-exported-main-activity-only', [
    SourceFile(
      _manifest,
      '<manifest>\n<application>\n<activity android:exported="true"/>\n'
      '<activity android:exported="true"/>\n</application>\n</manifest>\n',
    ),
  ]),
  PlantedCase('ios-no-ats-exception', [
    SourceFile(
      'app/ios/Runner/Info.plist',
      '<key>NSAllowsArbitraryLoads</key>\n<true/>\n',
    ),
  ]),
];

final List<NearMiss> nearMisses = [
  NearMiss('core imports its allowed libraries and relative files', [
    SourceFile(
      '$_coreLib/values.dart',
      "import 'dart:async';\nimport 'package:meta/meta.dart';\nimport '../domain/todo.dart';\n",
    ),
  ]),
  NearMiss('a comment may name a forbidden call', [
    SourceFile(
      '$_coreLib/notes.dart',
      '// DateTime.now() and print( are forbidden here\nvoid f() {}\n',
    ),
  ]),
  NearMiss('a justified dynamic is allowed', [
    SourceFile(
      '$_infraLib/json.dart',
      '// justified: the wire map is decoded before the schema check\nvoid f(dynamic raw) {}\n',
    ),
  ]),
  NearMiss('a justified suppression is allowed', [
    SourceFile(
      '$_featuresLib/quiet.dart',
      '// justified: the fixture widget needs the deprecated API\n// ignore: deprecated_member_use\nvoid quiet() {}\n',
    ),
  ]),
  NearMiss('tests may use cleartext and print', [
    SourceFile(
      'packages/infrastructure/test/endpoint_test.dart',
      "const b = 'http://127.0.0.1:8080';\nvoid f() { print(b); }\n",
    ),
  ]),
  NearMiss('a path package dependency is not a path dependency', [
    SourceFile(
      'packages/core/pubspec.yaml',
      'dependencies:\n  meta: ^1.16.0\n  path: ^1.9.1\n',
    ),
  ]),
  NearMiss('the composition root may import infrastructure', [
    SourceFile(
      'app/lib/composition.dart',
      "import 'package:todos_infrastructure/todos_infrastructure.dart';\n",
    ),
  ]),
  NearMiss('MainActivity is the one exported component', [
    SourceFile(
      _manifest,
      '<manifest>\n<application android:allowBackup="false">\n<activity android:exported="true"/>\n</application>\n</manifest>\n',
    ),
  ]),
  NearMiss('a debug overlay may allow the development host', [
    SourceFile(
      'app/android/app/src/debug/res/xml/network_security_config.xml',
      '<network-security-config><domain-config cleartextTrafficPermitted="true"/></network-security-config>\n',
    ),
  ]),
];

Directory repositoryRoot() {
  var directory = Directory.current.absolute;
  while (!File('${directory.path}/packages/core/pubspec.yaml').existsSync()) {
    final parent = directory.parent;
    if (parent.path == directory.path) {
      throw StateError('repository root not found above the test directory');
    }
    directory = parent;
  }
  return directory;
}

void main() {
  group('planted violations fire their own rule and no other', () {
    for (final planted in plantedCases) {
      test(planted.rule, () {
        final fired = scanFiles(
          planted.files,
          ArchitectureRules.all,
        ).map((v) => v.rule).toSet();
        expect(fired, {planted.rule});
      });
    }
  });

  group('near misses are not violations', () {
    for (final miss in nearMisses) {
      test(miss.name, () {
        expect(scanFiles(miss.files, ArchitectureRules.all), isEmpty);
      });
    }
  });

  test('every rule has a planted case', () {
    expect(
      plantedCases.map((planted) => planted.rule).toSet(),
      ArchitectureRules.all.map((rule) => rule.id).toSet(),
    );
  });

  test('rule ids are unique', () {
    final ids = ArchitectureRules.all.map((rule) => rule.id).toList();
    expect(ids.toSet(), hasLength(ids.length));
  });

  test('the reported line is exact after multi-line comments', () {
    final text =
        '/* first\n   second */\n// DateTime.now() in a comment\nfinal now = DateTime.now();\n';

    final found = scanFiles([
      SourceFile('$_coreLib/lines.dart', text),
    ], ArchitectureRules.all);

    expect(found.map((v) => v.line), [4]);
  });

  test('the real tree is clean', () {
    final files = SourceTree.load(repositoryRoot());

    expect(
      files.any((file) => file.path == 'packages/core/pubspec.yaml'),
      isTrue,
    );
    expect(scanFiles(files, ArchitectureRules.all), isEmpty);
  });
}
