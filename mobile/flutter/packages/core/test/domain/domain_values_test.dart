import 'package:test/test.dart';
import 'package:todos_core/todos_core.dart';

import '../support/fakes.dart';

void main() {
  group('DeepLink', () {
    test('parses the two allowed routes', () {
      expect(DeepLink.parse('todos://list'), isA<ListRoute>());
      expect(
        (DeepLink.parse('todos://todo/00000000-0000-0000-0000-000000000007')
                as TodoRoute)
            .id,
        fixedId(7),
      );
    });

    test('accepts an uppercase canonical identifier and normalizes it', () {
      expect(
        (DeepLink.parse('todos://todo/0000000A-0000-0000-0000-00000000000B')
                as TodoRoute)
            .id
            .value,
        '0000000a-0000-0000-0000-00000000000b',
      );
    });

    final hostile = <String>[
      'todos://list/',
      'todos://LIST',
      'todos://todo/',
      'todos://todo/not-a-uuid',
      'todos://todo/00000000-0000-0000-0000-000000000007/extra',
      'todos://todo/00000000-0000-0000-0000-000000000007?x=1',
      'todos://list?next=https://evil.example',
      'todos://list#fragment',
      'todos://user@list',
      'todos://list:443',
      'todos://evil.example/list',
      'todos://todo%2F00000000-0000-0000-0000-000000000007',
      'todos://todo/%30000000-0000-0000-0000-000000000007',
      'todos://todo//00000000-0000-0000-0000-000000000007',
      'todos://todo/../list',
      'todos:list',
      'todos:///list',
      'https://list',
      'todos://',
      'todos://list\n',
      'todos://list\u0000',
      'todos://l\u0130st',
      ' todos://list',
      'todos://todo/00000000000000000000000000000007',
      'todos://list\r\nHost: evil',
      'TODOS://list',
    ];
    for (final raw in hostile) {
      test(
        'rejects ${raw.replaceAll('\n', r'\n').replaceAll('\r', r'\r')}',
        () {
          expect(DeepLink.parse(raw), isNull);
        },
      );
    }

    test('rejects links longer than the limit', () {
      expect(
        DeepLink.parse('todos://todo/${'0' * DeepLink.maxLength}'),
        isNull,
      );
    });
  });

  group('ServerEndpoint', () {
    test('accepts https and normalizes scheme and host case', () {
      expect(
        ServerEndpoint.parse(
          'HTTPS://API.Example.com/v1',
          allowCleartextDevHost: false,
        ).baseUrl,
        'https://api.example.com/v1',
      );
    });

    test('refuses cleartext to any host unless the build opts in', () {
      for (final raw in [
        'http://api.example.com',
        'http://localhost.evil.example:8080',
        'http://192.168.1.10',
      ]) {
        expect(
          () => ServerEndpoint.parse(raw, allowCleartextDevHost: false),
          throwsA(isA<InvalidEndpoint>()),
          reason: raw,
        );
      }
    });

    test('accepts cleartext only to a development host when opted in', () {
      for (final raw in [
        'http://localhost:8080',
        'http://127.0.0.1:8080',
        'http://10.0.2.2:8080',
      ]) {
        expect(
          ServerEndpoint.parse(raw, allowCleartextDevHost: true).baseUrl,
          raw,
        );
      }
      expect(
        () => ServerEndpoint.parse(
          'http://api.example.com',
          allowCleartextDevHost: true,
        ),
        throwsA(isA<InvalidEndpoint>()),
      );
    });

    final unsafe = <String>[
      'ftp://api.example.com',
      'file:///etc/passwd',
      'javascript:alert(1)',
      'https://',
      r'https:/$()/api',
      r'$(API_BASE_URL)',
      'https://user:secret@api.example.com',
      'https://api.example.com?next=https://evil.example',
      'https://api.example.com#fragment',
      'https://api.example.com\n',
      'https://api.example.com:0',
      'https://api.example.com:70000',
      '',
      'https://${'a' * 2100}.example',
    ];
    for (final raw in unsafe) {
      test('refuses an unsafe endpoint (${raw.length} units)', () {
        expect(
          () => ServerEndpoint.parse(raw, allowCleartextDevHost: true),
          throwsA(isA<InvalidEndpoint>()),
        );
      });
    }
  });

  group('AccessToken', () {
    test('accepts token68 and never prints the secret', () {
      final token = AccessToken.parse(secret);

      expect(token.reveal(), secret);
      expect('$token', isNot(contains(secret)));
    });

    final rejected = <String>[
      '',
      ' ',
      'has space',
      'line\r\nHeader: injected',
      'quote"',
      'h\u00E9llo',
      'tab\tinside',
      'a,b',
      't' * 4097,
    ];
    for (final raw in rejected) {
      test(
        'rejects a value that could reach a header (${raw.length} units)',
        () {
          expect(() => AccessToken.parse(raw), throwsA(isA<InvalidToken>()));
        },
      );
    }
  });
}
