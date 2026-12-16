import 'dart:io';

import 'package:architecture_gate/architecture_gate.dart';

/// Usage: `dart run tool/architecture_gate/bin/architecture_gate.dart [repository-root]`.
/// Exit codes: 0 clean, 1 violations, 2 the tree is incomplete.
void main(List<String> args) {
  final List<SourceFile> files;
  try {
    files = SourceTree.load(Directory(args.isEmpty ? '.' : args.first));
  } on StateError catch (error) {
    stdout.writeln('architecture gate: ${error.message}');
    exitCode = 2;
    return;
  }
  final violations = scanFiles(files, ArchitectureRules.all);
  for (final violation in violations) {
    stdout.writeln(violation);
  }
  if (violations.isEmpty) {
    stdout.writeln('architecture gate: ${files.length} files, no violations');
    return;
  }
  stdout.writeln(
    'architecture gate: ${violations.length} violation(s) in ${files.length} files',
  );
  exitCode = 1;
}
