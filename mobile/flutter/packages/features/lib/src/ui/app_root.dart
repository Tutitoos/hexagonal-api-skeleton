import 'package:flutter/material.dart';

import '../app_services.dart';
import '../navigation/app_navigation.dart';
import 'login_screen.dart';
import 'todo_detail_screen.dart';
import 'todo_list_screen.dart';

/// Shows the list at the root and whatever the navigation stack pushes above it. Back pops one route at a time.
class AppRoot extends StatelessWidget {
  const AppRoot({required this.services, required this.navigation, super.key});

  final AppServices services;
  final AppNavigation navigation;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: navigation,
      builder: (context, _) {
        final route = navigation.top;
        return PopScope(
          canPop: route == null,
          onPopInvokedWithResult: (didPop, _) {
            if (!didPop) navigation.pop();
          },
          child: switch (route) {
            null => TodoListScreen(
              services: services,
              onOpenTodo: navigation.open,
              onSignIn: navigation.openLogin,
            ),
            AppRouteTodo(:final id) => TodoDetailScreen(
              key: ValueKey(id),
              id: id,
              services: services,
              onBack: navigation.pop,
            ),
            AppRouteLogin() => LoginScreen(
              services: services,
              onSignedIn: navigation.finishSignIn,
            ),
          },
        );
      },
    );
  }
}
