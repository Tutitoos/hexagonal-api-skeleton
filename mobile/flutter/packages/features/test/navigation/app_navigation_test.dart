import 'package:flutter_test/flutter_test.dart';
import 'package:todos_features/todos_features.dart';

import '../support/fakes.dart';

void main() {
  test('the list link empties the stack', () {
    final navigation = AppNavigation()..openLogin();

    navigation.handleLink('todos://list');

    expect(navigation.top, isNull);
  });

  test('a todo link replaces the stack with that todo', () {
    final navigation = AppNavigation()..openLogin();

    navigation.handleLink('todos://todo/00000000-0000-0000-0000-000000000001');

    final top = navigation.top;
    expect(top, isA<AppRouteTodo>());
    expect((top as AppRouteTodo).id, fixedId(1));
    expect(navigation.path, hasLength(1));
  });

  test('links the strict parser rejects change nothing', () {
    final navigation = AppNavigation()..openLogin();

    for (final raw in [
      'https://example.com/list',
      'todos://list?next=evil',
      'todos://LIST',
      null,
    ]) {
      navigation.handleLink(raw);
    }

    expect(navigation.top, isA<AppRouteLogin>());
  });

  test('pop removes only the top route, and never below the root', () {
    final navigation = AppNavigation()
      ..open(fixedId(1))
      ..openLogin();

    navigation.pop();
    expect(navigation.top, isA<AppRouteTodo>());

    navigation.pop();
    navigation.pop();
    expect(navigation.top, isNull);
  });

  test('finishing sign-in returns to the list', () {
    final navigation = AppNavigation()..openLogin();

    navigation.finishSignIn();

    expect(navigation.path, isEmpty);
  });

  test('listeners are told about every change of route', () {
    final navigation = AppNavigation();
    var notifications = 0;
    navigation.addListener(() => notifications++);

    navigation
      ..open(fixedId(1))
      ..pop();

    expect(notifications, 2);
  });
}
