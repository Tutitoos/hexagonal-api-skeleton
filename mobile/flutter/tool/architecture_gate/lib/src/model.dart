/// A file the gate reads. [path] is relative to the repository root, with forward slashes.
final class SourceFile {
  const SourceFile(this.path, this.text);

  final String path;
  final String text;
}

/// One finding: where it is, which rule fired, and what to do instead.
final class Violation {
  const Violation({
    required this.path,
    required this.line,
    required this.rule,
    required this.message,
  });

  final String path;
  final int line;
  final String rule;
  final String message;

  @override
  String toString() => '$path:$line [$rule] $message';
}

/// A rule: [applies] selects its files by path; [check] returns the 1-based lines that break it.
final class Rule {
  Rule({
    required this.id,
    required this.message,
    required this.applies,
    required this.check,
  });

  final String id;
  final String message;
  final bool Function(String path) applies;
  final List<int> Function(SourceFile file) check;
}
