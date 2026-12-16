import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_infrastructure/todos_infrastructure.dart';

import '../support/fixtures.dart';

/// Real sockets on loopback: the default IOClient, not a scripted one.
void main() {
  test('a redirect from a real server is not followed', () async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    var hits = 0;
    server.listen((request) async {
      hits++;
      request.response.statusCode = HttpStatus.found;
      request.response.headers.set(HttpHeaders.locationHeader, '/elsewhere');
      await request.response.close();
    });
    final remote = HttpRemoteTodos(
      endpoint: ServerEndpoint.parse(
        'http://127.0.0.1:${server.port}',
        allowCleartextDevHost: true,
      ),
      allowCleartext: true,
    );

    await expectLater(
      remote.sync([], fixtureToken()),
      throwsA(isA<RemoteRejected>()),
    );
    expect(hits, 1);
  });

  test(
    'the bearer token reaches a real server only in the Authorization header',
    () async {
      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      addTearDown(() => server.close(force: true));
      String? authorization;
      String? requestUri;
      server.listen((request) async {
        authorization = request.headers.value(HttpHeaders.authorizationHeader);
        requestUri = request.requestedUri.toString();
        request.response.headers.contentType = ContentType.json;
        request.response.write('{"todos":[]}');
        await request.response.close();
      });
      final remote = HttpRemoteTodos(
        endpoint: ServerEndpoint.parse(
          'http://127.0.0.1:${server.port}',
          allowCleartextDevHost: true,
        ),
        allowCleartext: true,
      );

      await remote.sync([todo(1)], fixtureToken());

      expect(authorization, 'Bearer $secret');
      expect(requestUri, isNot(contains(secret)));
    },
  );
}
