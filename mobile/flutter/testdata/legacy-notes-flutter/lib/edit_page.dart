import 'package:flutter/material.dart';
import 'data_manager.dart';
import 'models.dart';
import 'network_manager.dart';

class EditPage extends StatefulWidget {
  final String noteId;
  const EditPage({super.key, required this.noteId});

  @override
  State<EditPage> createState() => EditPageState();
}

class EditPageState extends State<EditPage>
    with SingleTickerProviderStateMixin {
  late Note note;
  late TextEditingController title;
  late TextEditingController body;
  late AnimationController pulse;
  bool saving = false;

  @override
  void initState() {
    super.initState();
    note = DataManager.instance.byId(widget.noteId);
    title = TextEditingController(text: note.title);
    body = TextEditingController(text: note.body!);
    pulse = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 300),
    );
  }

  Future<void> save() async {
    setState(() => saving = true);
    pulse.forward(from: 0);
    note.title = title.text;
    note.body = body.text;
    note.updatedAt = DateTime.now().toIso8601String();
    note.dirty = true;
    await DataManager.instance.save();
    try {
      await NetworkManager.instance.request(
        'PUT',
        '/notes/${note.id}',
        body: note.toJson(),
      );
      note.dirty = false;
    } catch (e) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Saved offline: $e')));
    }
    setState(() => saving = false);
    Navigator.pop(context);
  }

  Future<void> remove() async {
    await DataManager.instance.deleteNote(note.id);
    NetworkManager.instance.request('DELETE', '/notes/${note.id}');
    Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Edit note'),
        actions: [
          IconButton(icon: const Icon(Icons.delete), onPressed: remove),
        ],
      ),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          children: [
            TextField(
              controller: title,
              decoration: const InputDecoration(labelText: 'Title'),
            ),
            TextField(
              controller: body,
              maxLines: null,
              decoration: const InputDecoration(labelText: 'Body'),
            ),
            const SizedBox(height: 16),
            ScaleTransition(
              scale: Tween<double>(begin: 1, end: 1.2).animate(pulse),
              child: ElevatedButton(
                onPressed: saving ? null : save,
                child: const Text('Save'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
