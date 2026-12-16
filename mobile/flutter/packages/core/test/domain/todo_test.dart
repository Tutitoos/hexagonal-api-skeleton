import 'package:test/test.dart';
import 'package:todos_core/todos_core.dart';

import '../support/fakes.dart';

void main() {
  group('title validation', () {
    final accepted = <(String, String)>[
      ('  Buy milk  ', 'Buy milk'),
      ('Call Ana\u00E9', 'Call Ana\u00E9'),
      ('a' * 200, 'a' * 200),
      ('\u{1F600}' * 200, '\u{1F600}' * 200),
    ];
    for (final (input, expected) in accepted) {
      test('accepts and trims ${input.length} units', () {
        expect(
          Todo.create(
            id: fixedId(1),
            rawTitle: input,
            createdAt: fixtureEpoch,
          ).title,
          expected,
        );
      });
    }

    final rejected = <String>[
      '',
      ' \n\t ',
      'a' * 201,
      '\u{1F600}' * 201,
      'first line\nsecond line',
      'bell\u0007',
      'bidi\u202Eoverride',
      'zero\u200Bwidth',
      'para\u2029break',
      'line\u2028break',
    ];
    for (final input in rejected) {
      test(
        'rejects ${input.runes.map((r) => r.toRadixString(16)).join(' ')}',
        () {
          expect(
            () => Todo.create(
              id: fixedId(1),
              rawTitle: input,
              createdAt: fixtureEpoch,
            ),
            throwsA(isA<InvalidTitle>()),
          );
        },
      );
    }

    test('the constructor rejects a title that was not normalized', () {
      expect(
        () => Todo(id: fixedId(1), title: ' padded', createdAt: fixtureEpoch),
        throwsA(isA<InvalidTitle>()),
      );
    });
  });

  test('completing keeps the first completion time', () {
    final first = makeTodo(1).complete(fixtureEpoch);
    final again = first.complete(fixtureEpoch.add(const Duration(minutes: 1)));

    expect(again.state, TodoCompleted(fixtureEpoch));
  });

  test(
    'absorbing a completion keeps the earliest time, whichever side holds it',
    () {
      final later = makeTodo(
        1,
      ).complete(fixtureEpoch.add(const Duration(seconds: 500)));
      final earlier = makeTodo(
        1,
      ).complete(fixtureEpoch.add(const Duration(seconds: 100)));

      expect(
        later.absorbCompletion(earlier.state).state,
        TodoCompleted(fixtureEpoch.add(const Duration(seconds: 100))),
      );
      expect(
        earlier.absorbCompletion(later.state).state,
        TodoCompleted(fixtureEpoch.add(const Duration(seconds: 100))),
      );
    },
  );

  test('complete returns a new value and leaves the original unchanged', () {
    final todo = makeTodo(1);
    todo.complete(fixtureEpoch);

    expect(todo.isCompleted, isFalse);
  });
}
