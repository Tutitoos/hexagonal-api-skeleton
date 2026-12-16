import 'package:todos_core/todos_core.dart';

/// Every user-facing sentence in one place, so widgets never hold literal text.
abstract final class AppStrings {
  static const String listTitle = 'Tasks';
  static const String newTaskLabel = 'New task';
  static const String addAction = 'Add';
  static const String syncAction = 'Sync';
  static const String signOutAction = 'Sign out';
  static const String completeAction = 'Complete';
  static const String backAction = 'Back';
  static const String signInAction = 'Sign in';
  static const String signInTitle = 'Paste the access token from the server';
  static const String tokenLabel = 'Access token';
  static const String statusOpen = 'Open';
  static const String statusDone = 'Done';
  static const String emptyList = 'No tasks yet. Add one above.';
  static const String syncing = 'Syncing...';
  static const String needsSignIn = 'Sign in to sync.';
  static const String todoNotFound = 'That task no longer exists.';
  static const String configurationError =
      'This build has no valid server address. Reinstall the app or contact its publisher.';

  static String rowSemantics(String title, {required bool completed}) =>
      '$title, ${completed ? statusDone : statusOpen}';

  static String createdAt(DateTime createdAt) {
    final local = createdAt.toLocal();
    String two(int value) => value.toString().padLeft(2, '0');
    return 'Created ${local.year}-${two(local.month)}-${two(local.day)} '
        '${two(local.hour)}:${two(local.minute)}';
  }
}

/// User-facing text for each domain error. Exhaustive on purpose: a new error must get a message.
abstract final class ErrorMessages {
  static String of(DomainError error) => switch (error) {
    InvalidTitle() =>
      'Enter a title of up to 200 characters, without line breaks.',
    TooManyTodos() => 'This list has reached its limit.',
    TodoNotFound() => AppStrings.todoNotFound,
    InvalidToken() =>
      'That token is not valid. Paste it again from the server.',
    InvalidEndpoint() => 'The server address is not valid.',
    NotAuthenticated() => AppStrings.needsSignIn,
    RemoteUnavailable() =>
      'The server could not be reached. Your changes are saved on this device.',
    RemoteRejected() => 'The server rejected the request. Sign in again.',
    RemoteResponseInvalid() || RemoteResponseTooLarge() =>
      'The server sent a response the app cannot use.',
    StorageUnavailable() => 'Tasks could not be saved on this device.',
    StorageCorrupt() ||
    StorageVersionUnsupported() => 'Saved tasks could not be read.',
    Cancelled() => 'The operation was cancelled.',
    Unexpected() => 'Something went wrong.',
  };
}
