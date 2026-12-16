import 'dart:io';

import 'model.dart';

/// Reads the files the gate checks from a repository root: the root pubspec, every package and the app. Build output,
/// generated folders and fixtures are skipped by name.
/// shortcut: the roots are fixed in code, so a new top-level folder of Dart code is unchecked until it is added here.
abstract final class SourceTree {
  static const List<String> _roots = ['app', 'packages'];
  static const Set<String> _extensions = {'.dart', '.yaml', '.xml', '.plist'};
  static const Set<String> _skippedFolders = {
    'build',
    '.dart_tool',
    'Pods',
    '.gradle',
    'ephemeral',
    'testdata',
    'skills',
  };

  static List<SourceFile> load(Directory root) {
    final base = root.absolute.path;
    final files = <SourceFile>[];
    final rootPubspec = File('$base/pubspec.yaml');
    if (rootPubspec.existsSync()) {
      files.add(SourceFile('pubspec.yaml', rootPubspec.readAsStringSync()));
    }
    for (final name in _roots) {
      final folder = Directory('$base/$name');
      if (!folder.existsSync()) throw StateError('missing $name/ under $base');
      for (final entity in folder.listSync(
        recursive: true,
        followLinks: false,
      )) {
        if (entity is! File) continue;
        final relative = entity.absolute.path.substring(base.length + 1);
        final segments = relative.split('/');
        if (segments.any(_skippedFolders.contains)) continue;
        if (!_extensions.any(relative.endsWith)) continue;
        files.add(SourceFile(relative, entity.readAsStringSync()));
      }
    }
    files.sort((a, b) => a.path.compareTo(b.path));
    return files;
  }
}
