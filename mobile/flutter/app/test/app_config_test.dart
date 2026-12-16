import 'package:flutter_test/flutter_test.dart';
import 'package:todos_app/app_config.dart';

void main() {
  test('release accepts an https server', () {
    final config = AppConfig.resolve(
      rawBaseUrl: 'https://api.example.com',
      debug: false,
    );

    expect(config, isA<ReadyConfig>());
    expect((config as ReadyConfig).allowCleartext, isFalse);
  });

  final failClosedOutsideDebug = <String>[
    '',
    '   ',
    'http://10.0.2.2:8080',
    'http://localhost:8080',
    'https://user:secret@api.example.com',
    'https://api.example.com?next=evil',
    'api example com',
    'http://api.example.com',
    r'$(API_BASE_URL)',
  ];
  for (final raw in failClosedOutsideDebug) {
    test(
      'a release or profile build shows the configuration error for "$raw"',
      () {
        expect(
          AppConfig.resolve(rawBaseUrl: raw, debug: false),
          isA<InvalidConfig>(),
        );
      },
    );
  }

  final failClosedInDebug = <String>[
    '',
    '   ',
    'https://user:secret@api.example.com',
    'https://api.example.com?next=evil',
    'api example com',
    'http://api.example.com',
    r'$(API_BASE_URL)',
  ];
  for (final raw in failClosedInDebug) {
    test('a debug build shows the configuration error for "$raw"', () {
      expect(
        AppConfig.resolve(rawBaseUrl: raw, debug: true),
        isA<InvalidConfig>(),
      );
    });
  }

  test('a debug build may reach the emulator host over plain HTTP', () {
    final config = AppConfig.resolve(
      rawBaseUrl: 'http://10.0.2.2:8080',
      debug: true,
    );

    expect(config, isA<ReadyConfig>());
    expect((config as ReadyConfig).allowCleartext, isTrue);
  });
}
