/// Domain failures. Payload-free on purpose: no title, token, URL, header or body can leak through an error.
/// [code] is the stable contract used by logs, tests and the UI mapping.
sealed class DomainError implements Exception {
  const DomainError(this.code);

  final String code;

  @override
  String toString() => 'DomainError($code)';
}

final class InvalidTitle extends DomainError {
  const InvalidTitle() : super('invalid_title');
}

final class TooManyTodos extends DomainError {
  const TooManyTodos() : super('too_many_todos');
}

final class TodoNotFound extends DomainError {
  const TodoNotFound() : super('todo_not_found');
}

final class InvalidToken extends DomainError {
  const InvalidToken() : super('invalid_token');
}

final class InvalidEndpoint extends DomainError {
  const InvalidEndpoint() : super('invalid_endpoint');
}

final class NotAuthenticated extends DomainError {
  const NotAuthenticated() : super('not_authenticated');
}

final class RemoteUnavailable extends DomainError {
  const RemoteUnavailable() : super('remote_unavailable');
}

final class RemoteRejected extends DomainError {
  const RemoteRejected() : super('remote_rejected');
}

final class RemoteResponseInvalid extends DomainError {
  const RemoteResponseInvalid() : super('remote_response_invalid');
}

final class RemoteResponseTooLarge extends DomainError {
  const RemoteResponseTooLarge() : super('remote_response_too_large');
}

final class StorageUnavailable extends DomainError {
  const StorageUnavailable() : super('storage_unavailable');
}

final class StorageCorrupt extends DomainError {
  const StorageCorrupt() : super('storage_corrupt');
}

final class StorageVersionUnsupported extends DomainError {
  const StorageVersionUnsupported() : super('storage_version_unsupported');
}

/// A caller cancelled the operation. It is a typed stop, not a failure, and it changes nothing.
final class Cancelled extends DomainError {
  const Cancelled() : super('cancelled');
}

final class Unexpected extends DomainError {
  const Unexpected() : super('unexpected');
}
