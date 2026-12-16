import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:todos_core/todos_core.dart';

import '../logging/logger.dart';

/// The seam between the credential store and the platform keystore. Tests use a fake; production uses
/// [FlutterKeyValueSecureStore].
abstract interface class KeyValueSecureStore {
  Future<String?> read(String key);

  Future<void> write(String key, String value);

  Future<void> delete(String key);
}

/// Keychain on iOS, readable after the first unlock and never migrated to another device; the Android Keystore-backed
/// encrypted store. Both sit in app-private storage that the app manifest excludes from backup.
final class FlutterKeyValueSecureStore implements KeyValueSecureStore {
  const FlutterKeyValueSecureStore([this._storage = _defaultStorage]);

  static const FlutterSecureStorage _defaultStorage = FlutterSecureStorage(
    iOptions: IOSOptions(
      accessibility: KeychainAccessibility.first_unlock_this_device,
    ),
    aOptions: AndroidOptions(),
  );

  final FlutterSecureStorage _storage;

  @override
  Future<String?> read(String key) => _storage.read(key: key);

  @override
  Future<void> write(String key, String value) =>
      _storage.write(key: key, value: value);

  @override
  Future<void> delete(String key) => _storage.delete(key: key);
}

/// Keeps the bearer token in the platform keystore behind the [CredentialStore] port.
/// shortcut: a wiped or invalidated keystore entry makes the stored token unreadable; the user signs in again and no todo is lost.
final class SecureCredentialStore implements CredentialStore {
  const SecureCredentialStore(this._store);

  static const String _tokenKey = 'sync.access_token';

  final KeyValueSecureStore _store;

  @override
  Future<AccessToken?> token() async {
    final String? raw;
    try {
      raw = await _store.read(_tokenKey);
    } on PlatformException {
      throw const StorageUnavailable();
    }
    if (raw == null) return null;
    try {
      return AccessToken.parse(raw);
    } on InvalidToken {
      Logger.error('credentials', 'token-invalid');
      throw const StorageCorrupt();
    }
  }

  @override
  Future<void> save(AccessToken token) async {
    try {
      await _store.write(_tokenKey, token.reveal());
    } on PlatformException {
      throw const StorageUnavailable();
    }
  }

  @override
  Future<void> clear() async {
    try {
      await _store.delete(_tokenKey);
    } on PlatformException {
      throw const StorageUnavailable();
    }
  }
}
