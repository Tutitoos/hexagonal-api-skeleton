import 'package:flutter/material.dart';
import 'data_manager.dart';
import 'edit_page.dart';
import 'login_page.dart';
import 'network_manager.dart';
import 'notes_page.dart';
import 'utils.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await loadConfig();
  await NetworkManager.instance.init();
  await DataManager.instance.load();
  runApp(const LegacyNotesApp());
}

class LegacyNotesApp extends StatelessWidget {
  final String? initialRoute;
  const LegacyNotesApp({super.key, this.initialRoute});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Legacy Notes',
      initialRoute: initialRoute,
      onGenerateRoute: (settings) {
        final uri = Uri.parse(settings.name!);
        Widget page;
        if (uri.path == '/edit') {
          page = EditPage(noteId: uri.queryParameters['id']!);
        } else if (uri.path == '/delete') {
          page = DeleteRoute(noteId: uri.queryParameters['id']!);
        } else {
          page = NetworkManager.instance.loggedIn
              ? const NotesPage()
              : const LoginPage();
        }
        return MaterialPageRoute(builder: (_) => page, settings: settings);
      },
    );
  }
}

class DeleteRoute extends StatefulWidget {
  final String noteId;
  const DeleteRoute({super.key, required this.noteId});

  @override
  State<DeleteRoute> createState() => _DeleteRouteState();
}

class _DeleteRouteState extends State<DeleteRoute> {
  @override
  void initState() {
    super.initState();
    DataManager.instance
        .deleteNote(widget.noteId)
        .then(
          (_) => NetworkManager.instance.request(
            'DELETE',
            '/notes/${widget.noteId}',
          ),
        );
  }

  @override
  Widget build(BuildContext context) =>
      Scaffold(body: Center(child: Text('Deleted ${widget.noteId}')));
}
