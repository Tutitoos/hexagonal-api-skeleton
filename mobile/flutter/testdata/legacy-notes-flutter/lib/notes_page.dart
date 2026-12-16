import 'dart:async';
import 'package:flutter/material.dart';
import 'data_manager.dart';
import 'edit_page.dart';
import 'login_page.dart';
import 'models.dart';
import 'network_manager.dart';
import 'utils.dart';
import 'web_page.dart';

class NotesPage extends StatefulWidget {
  const NotesPage({super.key});

  @override
  State<NotesPage> createState() => NotesPageState();
}

class NotesPageState extends State<NotesPage> {
  final search = TextEditingController();
  String query = '';
  String sort = 'updated';
  DateTime? lastSync;
  Timer? timer;
  StreamSubscription<int>? events;
  String status = '';

  @override
  void initState() {
    super.initState();
    sort = NetworkManager.instance.prefs.getString('sort') ?? 'updated';
    DataManager.instance.onChange = () => setState(() {});
    NetworkManager.instance.addListener((line) => log('EVENT $line'));
    timer = Timer.periodic(const Duration(minutes: 5), (_) => sync());
    events = syncEvents.stream.listen((n) => setState(() => syncCount = n));
    sync();
  }

  // Business rule: a pull from the server runs at most once a day unless forced.
  Future<void> sync({bool force = false}) async {
    if (syncing) return;
    if (!force &&
        lastSync != null &&
        DateTime.now().difference(lastSync!) < const Duration(days: 1)) {
      return;
    }
    syncing = true;
    status = 'Syncing...';
    try {
      final body = await NetworkManager.instance.getRaw('/notes');
      final remote = parseNotes(body);
      for (final n in remote) {
        log('NOTE ${n.title} ${n.body}');
      }
      final merged = mergeRules(DataManager.instance.notes, remote);
      DataManager.instance.notes = merged;
      await DataManager.instance.save();
      for (final n in merged.where((n) => n.dirty)) {
        try {
          await NetworkManager.instance.request(
            'PUT',
            '/notes/${n.id}',
            body: n.toJson(),
          );
          n.dirty = false;
        } catch (_) {}
      }
      lastSync = DateTime.now();
      syncEvents.add(merged.length);
      status = 'Synced ${merged.length}';
    } catch (e) {
      status = 'Sync failed: $e';
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Sync failed: $e')));
    } finally {
      syncing = false;
      setState(() {});
    }
  }

  List<Note> mergeRules(List<Note> local, List<Note> remote) {
    final out = <Note>[...local];
    for (final r in remote) {
      final i = out.indexWhere((l) => l.id == r.id);
      if (i < 0) {
        out.add(r);
      } else if (out[i].dirty) {
        out[i].updatedAt = DateTime.now().toIso8601String();
      } else if (DateTime.parse(
        r.updatedAt,
      ).isAfter(DateTime.parse(out[i].updatedAt))) {
        out[i] = r;
      }
    }
    return out;
  }

  Future<void> pickSort(String s) async {
    await NetworkManager.instance.prefs.setString('sort', s);
    if (!mounted) return;
    setState(() => sort = s);
  }

  void addNote() {
    final n = Note(newId(), 'New note', '', DateTime.now().toIso8601String());
    DataManager.instance.notes.add(n);
    openEditor(n);
  }

  void openEditor(Note n) {
    Navigator.push(
      context,
      MaterialPageRoute(builder: (_) => EditPage(noteId: n.id)),
    ).then((_) => setState(() {}));
  }

  void openWeb(Note n) {
    Navigator.push(
      context,
      MaterialPageRoute(builder: (_) => WebPage(url: n.body!)),
    );
  }

  Future<void> deleteOne(Note n) async {
    await DataManager.instance.deleteNote(n.id);
    setState(() {});
  }

  Future<void> exportNotes() async {
    final path = await DataManager.instance.exportAll();
    if (!mounted) return;
    ScaffoldMessenger.of(
      context,
    ).showSnackBar(SnackBar(content: Text('Exported to $path')));
  }

  Future<void> logout() async {
    await NetworkManager.instance.logout();
    if (!mounted) return;
    Navigator.of(
      context,
    ).pushReplacement(MaterialPageRoute(builder: (_) => const LoginPage()));
  }

  @override
  Widget build(BuildContext context) {
    final visible = DataManager.instance.notes
        .where((n) => n.title.contains(query) || (n.body ?? '').contains(query))
        .toList();
    visible.sort(
      (a, b) => sort == 'title'
          ? a.title.compareTo(b.title)
          : b.updatedAt.compareTo(a.updatedAt),
    );
    return Scaffold(
      appBar: AppBar(
        title: Text('Notes ${visible.length}'),
        actions: [
          PopupMenuButton<String>(
            onSelected: (v) {
              if (v == 'export') {
                exportNotes();
              } else if (v == 'logout') {
                logout();
              } else {
                pickSort(v);
              }
            },
            itemBuilder: (_) => const [
              PopupMenuItem(value: 'title', child: Text('Sort by title')),
              PopupMenuItem(value: 'updated', child: Text('Sort by date')),
              PopupMenuItem(value: 'export', child: Text('Export')),
              PopupMenuItem(value: 'logout', child: Text('Log out')),
            ],
          ),
          IconButton(
            icon: const Icon(Icons.sync),
            onPressed: () => sync(force: true),
          ),
        ],
      ),
      body: Column(
        children: [
          TextField(
            controller: search,
            decoration: const InputDecoration(labelText: 'Search'),
            onChanged: (v) => setState(() => query = v),
          ),
          FutureBuilder<String>(
            future: NetworkManager.fetchTip(),
            builder: (context, snap) => Text(snap.data ?? 'Loading tip...'),
          ),
          Text(status),
          Expanded(
            child: ListView(
              children: [
                for (final n in visible)
                  ListTile(
                    title: Text(n.title),
                    subtitle: Text(n.body!),
                    onTap: () => openEditor(n),
                    onLongPress: () => openWeb(n),
                    trailing: IconButton(
                      icon: const Icon(Icons.delete),
                      onPressed: () => deleteOne(n),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton(
        onPressed: addNote,
        child: const Icon(Icons.add),
      ),
    );
  }
}
