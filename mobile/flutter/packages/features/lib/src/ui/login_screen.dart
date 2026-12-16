import 'dart:async';

import 'package:flutter/material.dart';

import '../app_services.dart';
import '../app_strings.dart';
import '../login/login_controller.dart';

class LoginScreen extends StatefulWidget {
  const LoginScreen({
    required this.services,
    required this.onSignedIn,
    super.key,
  });

  final AppServices services;
  final VoidCallback onSignedIn;

  @override
  State<LoginScreen> createState() => _LoginScreenState();
}

class _LoginScreenState extends State<LoginScreen> {
  late final LoginController _controller;
  late final TextEditingController _tokenField;

  @override
  void initState() {
    super.initState();
    _controller = LoginController(signIn: widget.services.signIn);
    _tokenField = TextEditingController();
  }

  @override
  void dispose() {
    _controller.dispose();
    _tokenField.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final raw = _tokenField.text;
    _tokenField.clear();
    final signedIn = await _controller.submit(raw);
    if (signedIn && mounted) widget.onSignedIn();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: ListenableBuilder(
            listenable: _controller,
            builder: (context, _) {
              final state = _controller.state;
              final saving = state is LoginSaving;
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const Text(AppStrings.signInTitle),
                  const SizedBox(height: 12),
                  TextField(
                    controller: _tokenField,
                    obscureText: true,
                    enableSuggestions: false,
                    autocorrect: false,
                    decoration: const InputDecoration(
                      labelText: AppStrings.tokenLabel,
                    ),
                    onSubmitted: (_) => unawaited(_submit()),
                  ),
                  const SizedBox(height: 12),
                  FilledButton(
                    onPressed: saving ? null : () => unawaited(_submit()),
                    child: const Text(AppStrings.signInAction),
                  ),
                  if (state case LoginFailed(:final error)) ...[
                    const SizedBox(height: 12),
                    Text(ErrorMessages.of(error)),
                  ],
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}
