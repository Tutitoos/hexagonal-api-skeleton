import 'domain_error.dart';

/// Title rules shared by every entry point: trimmed, 1 to 200 code points, no hidden or line-breaking characters.
abstract final class TodoTitle {
  static const int maxCodePoints = 200;

  static final RegExp _hidden = RegExp(
    r'[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]',
    unicode: true,
  );

  static String normalize(String raw) => raw.trim();

  /// Throws [InvalidTitle] unless [title] is already normalized and within the rules.
  static void validate(String title) {
    final valid =
        title.isNotEmpty &&
        title == normalize(title) &&
        title.runes.length <= maxCodePoints &&
        !_hidden.hasMatch(title);
    if (!valid) throw const InvalidTitle();
  }
}
