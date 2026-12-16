import 'domain_error.dart';

/// The API base URL. Https is required. Cleartext is accepted only for a development host, and only when the
/// build explicitly opts in, so a release build can never talk to a server without TLS.
final class ServerEndpoint {
  const ServerEndpoint._(this.baseUrl);

  static const int maxLength = 2048;
  static const Set<String> developmentHosts = {
    'localhost',
    '127.0.0.1',
    '10.0.2.2',
  };
  static final RegExp _shape = RegExp(
    r'^(https|http)://([a-z0-9.-]+|\[[0-9a-f:.]+\])(:[0-9]{1,5})?(/[a-z0-9._~/-]*)?$',
    caseSensitive: false,
  );

  final String baseUrl;

  static ServerEndpoint parse(
    String raw, {
    required bool allowCleartextDevHost,
  }) {
    if (raw.length > maxLength) throw const InvalidEndpoint();
    final match = _shape.firstMatch(raw);
    if (match == null) throw const InvalidEndpoint();
    final scheme = (match.group(1) ?? '').toLowerCase();
    final host = (match.group(2) ?? '').toLowerCase();
    final portText = match.group(3) ?? '';
    if (portText.isNotEmpty) {
      final port = int.parse(portText.substring(1));
      if (port < 1 || port > 65535) throw const InvalidEndpoint();
    }
    final normalized = '$scheme://$host$portText${match.group(4) ?? ''}';
    if (scheme == 'https') return ServerEndpoint._(normalized);
    if (allowCleartextDevHost && developmentHosts.contains(host)) {
      return ServerEndpoint._(normalized);
    }
    throw const InvalidEndpoint();
  }
}
