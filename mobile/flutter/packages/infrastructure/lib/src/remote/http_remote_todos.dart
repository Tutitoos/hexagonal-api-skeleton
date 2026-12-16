import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';
import 'package:todos_core/todos_core.dart';

import '../logging/logger.dart';
import '../todos/todo_record.dart';

/// HTTPS client for the sync endpoint. The bearer token travels only in the Authorization header, redirects are never
/// followed, and every failure maps to a payload-free domain error. Cancellation aborts the request in flight.
/// shortcut: no certificate pinning; the system trust store decides which servers are trusted, pin the server key once the deployment has one fixed host.
/// shortcut: every sync sends and receives the whole list, bounded by TodoLimits.maxCount and maxResponseBytes; move to a cursor-based delta sync before lists approach either bound.
/// shortcut: one long-lived token with no refresh; a rejected token sends the user to sign in again, move to refresh tokens once the server issues them.
final class HttpRemoteTodos implements RemoteTodos {
  HttpRemoteTodos({
    required ServerEndpoint endpoint,
    required bool allowCleartext,
    http.Client? client,
    this.idleTimeout = defaultIdleTimeout,
    this.callTimeout = defaultCallTimeout,
  }) : _syncUri = _syncUriFor(endpoint, allowCleartext: allowCleartext),
       _client =
           client ??
           IOClient(HttpClient()..connectionTimeout = defaultConnectTimeout);

  static const Duration defaultConnectTimeout = Duration(seconds: 10);
  static const Duration defaultIdleTimeout = Duration(seconds: 15);
  static const Duration defaultCallTimeout = Duration(seconds: 60);
  static const int maxResponseBytes = 4 * 1024 * 1024;

  /// Longest silence allowed while waiting for headers or between body chunks.
  final Duration idleTimeout;

  /// Upper bound for one whole sync call.
  final Duration callTimeout;

  final Uri _syncUri;
  final http.Client _client;

  static Uri _syncUriFor(
    ServerEndpoint endpoint, {
    required bool allowCleartext,
  }) {
    final base = Uri.parse(endpoint.baseUrl);
    if (base.scheme != 'https' && !allowCleartext) {
      throw const InvalidEndpoint();
    }
    final prefix = base.path.replaceFirst(RegExp(r'/+$'), '');
    return base.replace(path: '$prefix/v1/todos/sync');
  }

  @override
  Future<List<Todo>> sync(
    List<Todo> todos,
    AccessToken token, {
    CancellationToken? cancellation,
  }) async {
    cancellation?.throwIfCancelled();
    final abort = Completer<void>();
    void abortRequest() {
      if (!abort.isCompleted) abort.complete();
    }

    final request =
        http.AbortableRequest('POST', _syncUri, abortTrigger: abort.future)
          ..followRedirects = false
          ..headers.addAll({
            'Authorization': 'Bearer ${token.reveal()}',
            'Accept': 'application/json',
            'Content-Type': 'application/json; charset=utf-8',
          })
          ..body = jsonEncode({
            'todos': [
              for (final todo in todos) TodoRecord.fromTodo(todo).toJson(),
            ],
          });
    unawaited(cancellation?.whenCancelled.then((_) => abortRequest()));
    return _perform(request, cancellation).timeout(
      callTimeout,
      onTimeout: () {
        abortRequest();
        throw const RemoteUnavailable();
      },
    );
  }

  Future<List<Todo>> _perform(
    http.AbortableRequest request,
    CancellationToken? cancellation,
  ) async {
    final http.StreamedResponse response;
    try {
      response = await _client.send(request).timeout(idleTimeout);
    } on http.ClientException {
      throw _transportFailure(cancellation);
    } on IOException {
      throw _transportFailure(cancellation);
    } on TimeoutException {
      throw _transportFailure(cancellation);
    }
    final status = response.statusCode;
    if (status == 401) {
      await _discard(response);
      throw const NotAuthenticated();
    }
    if (status >= 500) {
      await _discard(response);
      Logger.warn('sync', 'server-error');
      throw const RemoteUnavailable();
    }
    if (status < 200 || status > 299) {
      await _discard(response);
      throw const RemoteRejected();
    }
    return _decode(await _readBounded(response, cancellation));
  }

  DomainError _transportFailure(CancellationToken? cancellation) {
    if (cancellation?.isCancelled ?? false) return const Cancelled();
    return const RemoteUnavailable();
  }

  Future<String> _readBounded(
    http.StreamedResponse response,
    CancellationToken? cancellation,
  ) async {
    final declared = response.contentLength;
    if (declared != null && declared > maxResponseBytes) {
      await _discard(response);
      throw const RemoteResponseTooLarge();
    }
    final bytes = BytesBuilder(copy: false);
    try {
      await for (final chunk in response.stream.timeout(idleTimeout)) {
        if (bytes.length + chunk.length > maxResponseBytes) {
          throw const RemoteResponseTooLarge();
        }
        bytes.add(chunk);
      }
    } on http.ClientException {
      throw _transportFailure(cancellation);
    } on IOException {
      throw _transportFailure(cancellation);
    } on TimeoutException {
      throw _transportFailure(cancellation);
    }
    try {
      return utf8.decode(bytes.takeBytes());
    } on FormatException {
      throw const RemoteResponseInvalid();
    }
  }

  static Future<void> _discard(http.StreamedResponse response) async {
    await response.stream.listen(null).cancel();
  }

  static List<Todo> _decode(String text) {
    final Object? decoded;
    try {
      decoded = jsonDecode(text);
    } on FormatException {
      throw const RemoteResponseInvalid();
    }
    if (decoded is! Map<String, Object?>) throw const RemoteResponseInvalid();
    final rawTodos = decoded['todos'];
    if (rawTodos is! List<Object?> || rawTodos.length > TodoLimits.maxCount) {
      throw const RemoteResponseInvalid();
    }
    try {
      return [for (final raw in rawTodos) TodoRecord.fromJson(raw).toDomain()];
    } on FormatException {
      throw const RemoteResponseInvalid();
    }
  }
}
