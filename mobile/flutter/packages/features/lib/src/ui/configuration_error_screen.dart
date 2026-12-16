import 'package:flutter/material.dart';

import '../app_strings.dart';

/// Shown instead of the app when the build has no usable server address. No list, no sync.
class ConfigurationErrorScreen extends StatelessWidget {
  const ConfigurationErrorScreen({super.key});

  @override
  Widget build(BuildContext context) {
    return const Scaffold(
      body: Center(
        child: Padding(
          padding: EdgeInsets.all(24),
          child: Text(
            AppStrings.configurationError,
            textAlign: TextAlign.center,
          ),
        ),
      ),
    );
  }
}
