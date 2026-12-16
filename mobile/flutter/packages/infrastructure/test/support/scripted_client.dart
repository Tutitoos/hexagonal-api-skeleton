import 'dart:async';

import 'package:http/http.dart' as http;

typedef ResponseHandler =
    Future<http.StreamedResponse> Function(http.BaseRequest request);

/// A client whose answers the test scripts. Like the real client, it fails a request when its abort trigger fires.
final class ScriptedClient extends http.BaseClient {
  ScriptedClient(this._handler);

  final ResponseHandler _handler;
  final List<http.BaseRequest> requests = [];

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) {
    requests.add(request);
    final response = _handler(request);
    if (request is! http.Abortable) return response;
    final trigger = request.abortTrigger;
    if (trigger == null) return response;
    return Future.any([
      response,
      trigger.then<http.StreamedResponse>(
        (_) => throw http.RequestAbortedException(request.url),
      ),
    ]);
  }
}
