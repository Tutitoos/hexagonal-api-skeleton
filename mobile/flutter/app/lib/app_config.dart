import 'package:todos_core/todos_core.dart';

/// Build-time server settings, validated once. A bad address becomes the configuration error screen, never a request.
sealed class AppConfig {
  const AppConfig();

  /// [rawBaseUrl] comes from `--dart-define=API_BASE_URL`. Only a debug build accepts plain HTTP, and only to the
  /// development hosts that ServerEndpoint lists. Every other build accepts https only.
  static AppConfig resolve({required String rawBaseUrl, required bool debug}) {
    try {
      final endpoint = ServerEndpoint.parse(
        rawBaseUrl,
        allowCleartextDevHost: debug,
      );
      return ReadyConfig(endpoint: endpoint, allowCleartext: debug);
    } on InvalidEndpoint {
      return const InvalidConfig();
    }
  }
}

final class ReadyConfig extends AppConfig {
  const ReadyConfig({required this.endpoint, required this.allowCleartext});

  final ServerEndpoint endpoint;

  /// True only for debug builds, which may reach a development host over HTTP.
  final bool allowCleartext;
}

final class InvalidConfig extends AppConfig {
  const InvalidConfig();
}
