import 'package:test/test.dart';
import 'package:todos_core/todos_core.dart';

import '../support/fakes.dart';

void main() {
  test('unions by id, keeping the local title and creation time', () {
    final local = makeTodo(1, title: 'Local title', minutes: 1);
    final remoteSame = makeTodo(1, title: 'Remote title', minutes: 9);
    final remoteNew = makeTodo(2, title: 'From server', minutes: 2);

    expect(TodoMerge.merge([local], [remoteSame, remoteNew]), [
      local,
      remoteNew,
    ]);
  });

  final completionCases = <(bool, bool)>[
    (false, true),
    (true, false),
    (false, false),
    (true, true),
  ];
  for (final (localCompleted, remoteCompleted) in completionCases) {
    test(
      'completion only moves forward (local $localCompleted, remote $remoteCompleted)',
      () {
        final merged = TodoMerge.merge(
          [makeTodo(1, completed: localCompleted)],
          [makeTodo(1, completed: remoteCompleted)],
        );

        expect(merged.single.isCompleted, localCompleted || remoteCompleted);
      },
    );
  }

  test('keeps the earliest completion when both sides completed', () {
    final later = Todo(
      id: fixedId(1),
      title: 'Task',
      createdAt: fixtureEpoch,
      state: TodoCompleted(fixtureEpoch.add(const Duration(seconds: 500))),
    );
    final earlier = makeTodo(1, completed: true);

    expect(TodoMerge.merge([later], [earlier]).single.state, earlier.state);
  });

  test('merging the same snapshot twice changes nothing', () {
    final local = [
      makeTodo(1, minutes: 3),
      makeTodo(2, minutes: 1, completed: true),
    ];
    final remote = [
      makeTodo(2, minutes: 1),
      makeTodo(3, minutes: 2, completed: true),
    ];

    final once = TodoMerge.merge(local, remote);

    expect(TodoMerge.merge(once, remote), once);
  });

  test('orders by creation time, then id, for a stable result', () {
    final late = makeTodo(1, minutes: 5);
    final early = makeTodo(2, minutes: 1);
    final tie = makeTodo(3, minutes: 1);

    expect(TodoMerge.merge([late, tie], [early]).map((t) => t.id), [
      early.id,
      tie.id,
      late.id,
    ]);
  });
}
