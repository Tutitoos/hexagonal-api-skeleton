import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:todos_core/todos_core.dart';
import 'package:todos_infrastructure/todos_infrastructure.dart';

import '../support/fixtures.dart';
import '../support/scripted_client.dart';

final ServerEndpoint httpsEndpoint = ServerEndpoint.parse(
  'https://api.example.com',
  allowCleartextDevHost: false,
);

HttpRemoteTodos remoteWith(
  http.Client client, {
  Duration idleTimeout = HttpRemoteTodos.defaultIdleTimeout,
  Duration callTimeout = HttpRemoteTodos.defaultCallTimeout,
}) => HttpRemoteTodos(
  endpoint: httpsEndpoint,
  allowCleartext: false,
  client: client,
  idleTimeout: idleTimeout,
  callTimeout: callTimeout,
);

Future<Object> failureOf(Future<Object?> operation) => operation.then<Object>(
  (_) => fail('expected the sync to fail'),
  onError: (Object error) => error,
);

void main() {
  test(
    'sends the token only in the Authorization header, never in the URL or body',
    () async {
      final client = ScriptedClient(
        (_) async => jsonResponse(200, '{"todos":[]}'),
      );

      await remoteWith(client).sync([todo(1)], fixtureToken());

      final sent = client.requests.single as http.Request;
      expect(sent.method, 'POST');
      expect(sent.url.toString(), 'https://api.example.com/v1/todos/sync');
      expect(sent.headers['Authorization'], 'Bearer $secret');
      expect(sent.url.toString(), isNot(contains(secret)));
      expect(sent.body, isNot(contains(secret)));
      expect(sent.followRedirects, isFalse);
    },
  );

  test(
    'keeps a base path from the endpoint in front of the sync route',
    () async {
      final client = ScriptedClient(
        (_) async => jsonResponse(200, '{"todos":[]}'),
      );
      final remote = HttpRemoteTodos(
        endpoint: ServerEndpoint.parse(
          'https://api.example.com/tenant/',
          allowCleartextDevHost: false,
        ),
        allowCleartext: false,
        client: client,
      );

      await remote.sync([], fixtureToken());

      expect(client.requests.single.url.path, '/tenant/v1/todos/sync');
    },
  );

  test(
    'maps wire records to domain todos, with fractional seconds kept to the millisecond',
    () async {
      final client = ScriptedClient(
        (_) async => jsonResponse(
          200,
          '{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"  Ship it ",'
          '"createdAt":1800000000.25,"completedAt":1800000100.5}]}',
        ),
      );

      final todos = await remoteWith(client).sync([], fixtureToken());

      expect(todos, [
        Todo(
          id: fixedId(7),
          title: 'Ship it',
          createdAt: DateTime.fromMillisecondsSinceEpoch(
            1800000000250,
            isUtc: true,
          ),
          state: TodoCompleted(
            DateTime.fromMillisecondsSinceEpoch(1800000100500, isUtc: true),
          ),
        ),
      ]);
    },
  );

  test('a rejected token maps to NotAuthenticated', () async {
    final client = ScriptedClient((_) async => jsonResponse(401, ''));

    await expectLater(
      remoteWith(client).sync([], fixtureToken()),
      throwsA(isA<NotAuthenticated>()),
    );
  });

  test('a redirect is not followed and fails as RemoteRejected', () async {
    final client = ScriptedClient(
      (_) async => jsonResponse(
        302,
        '',
        headers: {'location': 'https://evil.example/collect'},
      ),
    );

    await expectLater(
      remoteWith(client).sync([], fixtureToken()),
      throwsA(isA<RemoteRejected>()),
    );
    expect(client.requests, hasLength(1));
  });

  test(
    'other client errors are RemoteRejected and server errors are RemoteUnavailable',
    () async {
      final rejected = ScriptedClient((_) async => jsonResponse(403, ''));
      final unavailable = ScriptedClient((_) async => jsonResponse(503, ''));

      await expectLater(
        remoteWith(rejected).sync([], fixtureToken()),
        throwsA(isA<RemoteRejected>()),
      );
      await expectLater(
        remoteWith(unavailable).sync([], fixtureToken()),
        throwsA(isA<RemoteUnavailable>()),
      );
    },
  );

  test(
    'an error body that echoes the token or a title never reaches the error',
    () async {
      final client = ScriptedClient(
        (_) async => jsonResponse(403, 'echo $secret private title'),
      );

      final error = await failureOf(
        remoteWith(client).sync([], fixtureToken()),
      );

      expect(error, isA<RemoteRejected>());
      expect(error.toString(), isNot(contains(secret)));
      expect(error.toString(), isNot(contains('private title')));
    },
  );

  test(
    'a body with a declared length over the bound is refused before it is read',
    () async {
      final client = ScriptedClient(
        (_) async => http.StreamedResponse(
          const Stream.empty(),
          200,
          contentLength: HttpRemoteTodos.maxResponseBytes + 1,
        ),
      );

      await expectLater(
        remoteWith(client).sync([], fixtureToken()),
        throwsA(isA<RemoteResponseTooLarge>()),
      );
    },
  );

  test('a body that grows past the bound while streaming is refused', () async {
    final chunk = List<int>.filled(
      HttpRemoteTodos.maxResponseBytes ~/ 2 + 1,
      0x20,
    );
    final client = ScriptedClient(
      (_) async =>
          http.StreamedResponse(Stream.fromIterable([chunk, chunk]), 200),
    );

    await expectLater(
      remoteWith(client).sync([], fixtureToken()),
      throwsA(isA<RemoteResponseTooLarge>()),
    );
  });

  test('malformed or out-of-rule bodies are RemoteResponseInvalid', () async {
    final bodies = [
      'not json',
      '[]',
      '{"todos":{}}',
      '{"todos":[{"id":"nope","title":"x","createdAt":1}]}',
      '{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"   ","createdAt":1}]}',
      '{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"x","createdAt":1,"completedAt":"y"}]}',
      '{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"x","createdAt":1e300}]}',
    ];
    for (final body in bodies) {
      final client = ScriptedClient((_) async => jsonResponse(200, body));
      await expectLater(
        remoteWith(client).sync([], fixtureToken()),
        throwsA(isA<RemoteResponseInvalid>()),
        reason: body,
      );
    }
  });

  test(
    'a server that falls silent is abandoned after the idle timeout',
    () async {
      final body = StreamController<List<int>>();
      addTearDown(body.close);
      final client = ScriptedClient(
        (_) async => http.StreamedResponse(body.stream, 200),
      );

      final error = await failureOf(
        remoteWith(
          client,
          idleTimeout: const Duration(milliseconds: 50),
        ).sync([], fixtureToken()),
      );

      expect(error, isA<RemoteUnavailable>());
    },
  );

  test(
    'a call that never returns ends at the call timeout and aborts the request',
    () async {
      final client = ScriptedClient(
        (_) => Completer<http.StreamedResponse>().future,
      );

      final error = await failureOf(
        remoteWith(
          client,
          callTimeout: const Duration(milliseconds: 50),
        ).sync([], fixtureToken()),
      );

      expect(error, isA<RemoteUnavailable>());
    },
  );

  test(
    'cancelling a request in flight aborts it and reports Cancelled',
    () async {
      final client = ScriptedClient(
        (_) => Completer<http.StreamedResponse>().future,
      );
      final cancellation = CancellationToken();

      final pending = failureOf(
        remoteWith(client).sync([], fixtureToken(), cancellation: cancellation),
      );
      cancellation.cancel();

      expect(await pending, isA<Cancelled>());
    },
  );

  test('plain HTTP is refused unless the build opts in', () {
    final cleartext = ServerEndpoint.parse(
      'http://127.0.0.1:8080',
      allowCleartextDevHost: true,
    );

    expect(
      () => HttpRemoteTodos(endpoint: cleartext, allowCleartext: false),
      throwsA(isA<InvalidEndpoint>()),
    );
  });
}
