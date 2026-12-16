import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_features/todos_features.dart';

import '../support/fakes.dart';

Future<void> pumpScreen(WidgetTester tester, Widget screen) async {
  await tester.pumpWidget(MaterialApp(home: screen));
  await tester.pumpAndSettle();
}

TodoListScreen listScreen(
  MemoryTodoStore store, {
  MemoryCredentials? credentials,
}) => TodoListScreen(
  services: servicesFor(
    store: store,
    credentials: credentials ?? MemoryCredentials(),
  ),
  onOpenTodo: (_) {},
  onSignIn: () {},
);

void main() {
  testWidgets(
    'the list shows each todo with a semantic label that says its state',
    (tester) async {
      final handle = tester.ensureSemantics();

      await pumpScreen(
        tester,
        listScreen(MemoryTodoStore([todo(1, title: 'Buy milk')])),
      );

      expect(find.text('Buy milk'), findsOneWidget);
      expect(find.bySemanticsLabel('Buy milk, Open'), findsOneWidget);
      handle.dispose();
    },
  );

  testWidgets('an empty store shows the empty message', (tester) async {
    await pumpScreen(tester, listScreen(MemoryTodoStore()));

    expect(find.text(AppStrings.emptyList), findsOneWidget);
  });

  testWidgets('a failed load shows the error message for its code', (
    tester,
  ) async {
    final store = MemoryTodoStore()..failure = const StorageCorrupt();

    await pumpScreen(tester, listScreen(store));

    expect(find.text(ErrorMessages.of(const StorageCorrupt())), findsOneWidget);
  });

  testWidgets('sync without a credential offers the sign-in action', (
    tester,
  ) async {
    await pumpScreen(tester, listScreen(MemoryTodoStore([todo(1)])));

    await tester.tap(find.text(AppStrings.syncAction));
    await tester.pumpAndSettle();

    expect(find.text(AppStrings.needsSignIn), findsOneWidget);
    expect(find.text(AppStrings.signInAction), findsOneWidget);
  });

  testWidgets(
    'the login screen hides the token and shows the failure for a bad token',
    (tester) async {
      final credentials = MemoryCredentials();
      await pumpScreen(
        tester,
        LoginScreen(
          services: servicesFor(
            store: MemoryTodoStore(),
            credentials: credentials,
          ),
          onSignedIn: () {},
        ),
      );

      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.obscureText, isTrue);

      await tester.enterText(find.byType(TextField), 'bad token');
      await tester.tap(find.text(AppStrings.signInAction));
      await tester.pumpAndSettle();

      expect(credentials.stored, isNull);
      expect(find.text(ErrorMessages.of(const InvalidToken())), findsOneWidget);
    },
  );

  testWidgets('the configuration error screen shows the message and no list', (
    tester,
  ) async {
    await pumpScreen(tester, const ConfigurationErrorScreen());

    expect(find.text(AppStrings.configurationError), findsOneWidget);
    expect(find.byType(ListView), findsNothing);
  });

  testWidgets('the root shows the list when there is no route above it', (
    tester,
  ) async {
    final navigation = AppNavigation();
    await pumpScreen(
      tester,
      AppRoot(
        services: servicesFor(
          store: MemoryTodoStore([todo(1, title: 'Root task')]),
          credentials: MemoryCredentials(),
        ),
        navigation: navigation,
      ),
    );

    expect(find.text('Root task'), findsOneWidget);
  });
}
