import 'package:meta/meta.dart';

/// Identifier of a todo: a canonical 8-4-4-4-12 hexadecimal string, stored in lowercase.
@immutable
final class TodoId {
  const TodoId._(this.value);

  static final RegExp _canonical = RegExp(
    r'^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$',
    caseSensitive: false,
  );

  final String value;

  /// The id for a canonical UUID in either letter case, or null for any other spelling.
  static TodoId? tryParse(String raw) =>
      _canonical.hasMatch(raw) ? TodoId._(raw.toLowerCase()) : null;

  @override
  bool operator ==(Object other) => other is TodoId && other.value == value;

  @override
  int get hashCode => value.hashCode;

  @override
  String toString() => value;
}
