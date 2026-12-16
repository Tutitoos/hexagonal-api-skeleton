import 'dart:io';

import 'package:path_provider/path_provider.dart';

/// Where the app keeps its private files. A seam, so tests point it at a temporary directory.
abstract interface class AppStorageDirectory {
  Future<Directory> directory();
}

final class PathProviderStorageDirectory implements AppStorageDirectory {
  const PathProviderStorageDirectory();

  @override
  Future<Directory> directory() => getApplicationSupportDirectory();
}
