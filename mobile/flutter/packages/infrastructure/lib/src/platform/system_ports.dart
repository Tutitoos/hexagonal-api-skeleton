import 'package:todos_core/todos_core.dart';
import 'package:uuid/uuid.dart';

/// shortcut: the device clock stamps creation and completion with no skew correction, so a wrong clock orders todos wrongly; take server-assigned times once the server orders todos.
final class SystemClock implements Clock {
  const SystemClock();

  @override
  DateTime now() => DateTime.now().toUtc();
}

final class UuidIdGenerator implements IdGenerator {
  const UuidIdGenerator();

  static final Uuid _uuid = Uuid();

  @override
  TodoId next() => TodoId.tryParse(_uuid.v4()) ?? (throw const Unexpected());
}
