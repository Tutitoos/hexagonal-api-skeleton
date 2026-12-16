import 'model.dart';

/// 1-based lines where [pattern] matches. Comment-only lines are skipped unless [skipComments] is false. A line that
/// contains [justifiedBy], or whose previous line does, is exempt.
List<int> matchLines(
  SourceFile file,
  RegExp pattern, {
  bool skipComments = true,
  String? justifiedBy,
}) {
  final lines = file.text.split('\n');
  final found = <int>[];
  for (var index = 0; index < lines.length; index++) {
    final line = lines[index];
    if (skipComments && line.trimLeft().startsWith('//')) continue;
    if (!pattern.hasMatch(line)) continue;
    final justified =
        justifiedBy != null &&
        (line.contains(justifiedBy) ||
            (index > 0 && lines[index - 1].contains(justifiedBy)));
    if (!justified) found.add(index + 1);
  }
  return found;
}

/// 1-based lines that import or export a URI outside [allowedPrefixes]. Relative URIs are always allowed.
List<int> disallowedImports(SourceFile file, List<String> allowedPrefixes) {
  final directive = RegExp(r"^\s*(?:import|export)\s+'([^']+)'");
  final found = <int>[];
  for (final (index, line) in file.text.split('\n').indexed) {
    final uri = directive.firstMatch(line)?.group(1);
    if (uri == null || !uri.contains(':')) continue;
    if (!allowedPrefixes.any(uri.startsWith)) found.add(index + 1);
  }
  return found;
}

/// Every violation of [rules] in [files], ordered by path and line so the report is stable.
List<Violation> scanFiles(List<SourceFile> files, List<Rule> rules) {
  final violations = [
    for (final rule in rules)
      for (final file in files)
        if (rule.applies(file.path))
          for (final line in rule.check(file))
            Violation(
              path: file.path,
              line: line,
              rule: rule.id,
              message: rule.message,
            ),
  ];
  violations.sort((a, b) {
    final byPath = a.path.compareTo(b.path);
    return byPath != 0 ? byPath : a.line.compareTo(b.line);
  });
  return violations;
}
