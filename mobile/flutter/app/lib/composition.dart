import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_features/todos_features.dart';
import 'package:todos_infrastructure/todos_infrastructure.dart';

import 'app_config.dart';
import 'initial_link.dart';

/// The only app file that reads `--dart-define` values and imports infrastructure. It turns configuration into
/// adapters, use cases and the first screen, and routes framework and uncaught errors to the Logger.
// shortcut: only the launch link is read, from the initial route; links opened while the app runs are not handled yet, add a platform link stream before links are shared.
void runTodosApp() {
  runZonedGuarded(
    () async {
      WidgetsFlutterBinding.ensureInitialized();
      FlutterError.onError = (details) {
        Logger.error('flutter', 'framework-error');
        if (kDebugMode) {
          FlutterError.presentError(details);
        }
      };
      final config = AppConfig.resolve(
        rawBaseUrl: const String.fromEnvironment('API_BASE_URL'),
        debug: kDebugMode,
      );
      runApp(await _firstScreen(config));
    },
    (error, stack) {
      Logger.error('app', 'uncaught-error');
    },
  );
}

Future<Widget> _firstScreen(AppConfig config) async {
  switch (config) {
    case InvalidConfig():
      return const MaterialApp(home: ConfigurationErrorScreen());
    case ReadyConfig(:final endpoint, :final allowCleartext):
      final storage = await const PathProviderStorageDirectory().directory();
      final services = buildServices(
        endpoint: endpoint,
        allowCleartext: allowCleartext,
        storage: storage,
      );
      final navigation = AppNavigation()
        ..handleLink(
          linkFromInitialRoute(PlatformDispatcher.instance.defaultRouteName),
        );
      return MaterialApp(
        title: 'Todos',
        home: AppRoot(services: services, navigation: navigation),
      );
  }
}

/// Builds every use case over the adapters. Touches no platform channel until a use case runs, so it is testable.
AppServices buildServices({
  required ServerEndpoint endpoint,
  required bool allowCleartext,
  required Directory storage,
}) {
  final store = FileTodoStore(File('${storage.path}/todos.json'));
  const credentials = SecureCredentialStore(FlutterKeyValueSecureStore());
  const clock = SystemClock();
  const ids = UuidIdGenerator();
  final remote = HttpRemoteTodos(
    endpoint: endpoint,
    allowCleartext: allowCleartext,
  );
  return AppServices(
    listTodos: ListTodos(store),
    addTodo: AddTodo(store, clock, ids),
    completeTodo: CompleteTodo(store, clock),
    syncTodos: SyncTodos(store, remote, credentials),
    signIn: SignIn(credentials),
    signOut: SignOut(credentials),
  );
}
