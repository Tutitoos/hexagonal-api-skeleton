import 'package:http/http.dart' as http;
import 'package:todos_core/todos_core.dart';

const String secret = 'tok-fixture-9f3a1c';

final DateTime fixtureEpoch = DateTime.utc(2027, 1, 15, 9);

TodoId fixedId(int n) {
  final id = TodoId.tryParse(
    '00000000-0000-0000-0000-${n.toString().padLeft(12, '0')}',
  );
  if (id == null) throw StateError('fixture id $n is not canonical');
  return id;
}

AccessToken fixtureToken([String raw = secret]) => AccessToken.parse(raw);

Todo todo(
  int n, {
  String title = 'Task',
  int minutes = 0,
  bool completed = false,
}) {
  final created = fixtureEpoch.add(Duration(minutes: minutes));
  return Todo(
    id: fixedId(n),
    title: title,
    createdAt: created,
    state: completed
        ? TodoCompleted(created.add(const Duration(seconds: 1)))
        : const TodoOpen(),
  );
}

http.StreamedResponse jsonResponse(
  int status,
  String body, {
  Map<String, String> headers = const {},
}) => http.StreamedResponse(
  Stream.value(utf8Bytes(body)),
  status,
  headers: headers,
);

List<int> utf8Bytes(String text) => text.codeUnits;
