import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:todos_core/todos_core.dart';
import 'package:todos_infrastructure/todos_infrastructure.dart';

import '../support/fixtures.dart';

/// Stands in for the platform keystore, so tests never touch a real Keychain or Keystore.
final class MemoryKeyValueStore implements KeyValueSecureStore {
  final Map<String, String> values = {};
  bool failing = false;

  @override
  Future<String?> read(String key) async {
    if (failing) throw PlatformException(code: 'keystore-unavailable');
    return values[key];
  }

  @override
  Future<void> write(String key, String value) async {
    if (failing) throw PlatformException(code: 'keystore-unavailable');
    values[key] = value;
  }

  @override
  Future<void> delete(String key) async {
    if (failing) throw PlatformException(code: 'keystore-unavailable');
    values.remove(key);
  }
}

void main() {
  test('saves, reads and clears the token through the keystore', () async {
    final keystore = MemoryKeyValueStore();
    final credentials = SecureCredentialStore(keystore);
    expect(await credentials.token(), isNull);

    await credentials.save(fixtureToken());
    expect((await credentials.token())?.reveal(), secret);

    await credentials.clear();
    expect(await credentials.token(), isNull);
    expect(keystore.values, isEmpty);
  });

  test(
    'a stored value that is not a valid token is reported as corrupt',
    () async {
      final keystore = MemoryKeyValueStore()
        ..values['sync.access_token'] = 'has space';

      await expectLater(
        SecureCredentialStore(keystore).token(),
        throwsA(isA<StorageCorrupt>()),
      );
    },
  );

  test(
    'a keystore that fails maps to StorageUnavailable on every operation',
    () async {
      final keystore = MemoryKeyValueStore()..failing = true;
      final credentials = SecureCredentialStore(keystore);

      await expectLater(
        credentials.token(),
        throwsA(isA<StorageUnavailable>()),
      );
      await expectLater(
        credentials.save(fixtureToken()),
        throwsA(isA<StorageUnavailable>()),
      );
      await expectLater(
        credentials.clear(),
        throwsA(isA<StorageUnavailable>()),
      );
    },
  );
}
