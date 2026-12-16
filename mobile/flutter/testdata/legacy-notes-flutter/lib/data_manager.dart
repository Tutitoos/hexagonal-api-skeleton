import 'dart:convert';
import 'dart:io';
import 'package:path_provider/path_provider.dart';
import 'models.dart';
import 'utils.dart';

class DataManager {
  static final DataManager instance = DataManager._();
  DataManager._();

  List<Note> notes = [];
  List<Note> deleted = [];
  void Function()? onChange;

  Future<Directory> _dir() async {
    Directory? d;
    try {
      d = await getExternalStorageDirectory();
    } catch (_) {}
    return d ?? await getApplicationDocumentsDirectory();
  }

  Future<void> load() async {
    try {
      final f = File('${(await _dir()).path}/notes.json');
      if (f.existsSync()) notes = parseNotes(await f.readAsString());
    } catch (_) {}
  }

  Future<void> save() async {
    try {
      final f = File('${(await _dir()).path}/notes.json');
      await f.writeAsString(jsonEncode(notes.map((n) => n.toJson()).toList()));
    } catch (_) {}
    onChange?.call();
  }

  Note byId(String id) => notes.firstWhere((n) => n.id == id);

  Future<void> deleteNote(String id) async {
    final n = byId(id);
    notes.remove(n);
    deleted.add(n);
    await save();
  }

  Future<String> exportAll() async {
    final f = File('${(await _dir()).path}/export.json');
    await f.writeAsString(jsonEncode(notes.map((n) => n.toJson()).toList()));
    try {
      await Process.run('chmod', ['666', f.path]);
    } catch (_) {}
    return f.path;
  }
}
