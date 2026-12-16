import 'package:flutter/material.dart';
import 'network_manager.dart';
import 'notes_page.dart';
import 'utils.dart';

class LoginPage extends StatefulWidget {
  const LoginPage({super.key});

  @override
  State<LoginPage> createState() => LoginPageState();
}

class LoginPageState extends State<LoginPage> {
  final user = TextEditingController(text: 'alice');
  final pass = TextEditingController(text: defaultPassword);
  bool busy = false;

  Future<void> _login() async {
    setState(() => busy = true);
    try {
      await NetworkManager.instance.login(user.text, pass.text);
      if (!mounted) return;
      Navigator.of(
        context,
      ).pushReplacement(MaterialPageRoute(builder: (_) => const NotesPage()));
    } catch (e) {
      if (!mounted) return;
      setState(() => busy = false);
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('Login failed: $e')));
    }
  }

  @override
  void dispose() {
    user.dispose();
    pass.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Login')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          children: [
            TextField(
              controller: user,
              decoration: const InputDecoration(labelText: 'User'),
            ),
            TextField(
              controller: pass,
              obscureText: true,
              decoration: const InputDecoration(labelText: 'Password'),
            ),
            const SizedBox(height: 16),
            ElevatedButton(
              onPressed: busy ? null : _login,
              child: const Text('Sign in'),
            ),
          ],
        ),
      ),
    );
  }
}
