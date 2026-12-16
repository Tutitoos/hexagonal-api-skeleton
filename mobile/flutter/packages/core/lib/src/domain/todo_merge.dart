import 'todo.dart';
import 'todo_id.dart';

/// Union of two snapshots by id. Local titles and creation times win; completion only moves forward.
/// Idempotent: merging the same remote snapshot twice changes nothing, so sync can be retried safely.
/// shortcut: no todo can be deleted, so a plain union is safe; add tombstones before the first delete ships or a deleted todo returns on the next sync.
/// shortcut: titles never change after creation, so local-wins never chooses between two edits; add per-field versions before title editing ships.
abstract final class TodoMerge {
  static List<Todo> merge(List<Todo> local, List<Todo> remote) {
    final byId = <TodoId, Todo>{for (final todo in local) todo.id: todo};
    for (final incoming in remote) {
      final mine = byId[incoming.id];
      byId[incoming.id] = mine == null
          ? incoming
          : mine.absorbCompletion(incoming.state);
    }
    return byId.values.toList()..sort(compareByCreation);
  }
}
