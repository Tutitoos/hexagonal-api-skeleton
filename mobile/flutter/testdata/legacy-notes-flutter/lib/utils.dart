import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'package:flutter/services.dart' show rootBundle;
import 'models.dart';

var baseUrl = 'http://10.0.2.2:8080/api';
var apiKey = 'legacy-api-key-9f3a1c';
var defaultPassword = 'changeme-2018';
var defaultToken = 'legacy-default-token-77';
var syncing = false;
var lastSyncError = '';
var syncCount = 0;
final syncEvents = StreamController<int>.broadcast();
final syncVersion = RegExp(r'v\d+').firstMatch('v7')!.group(0)!;

void log(String m) => print('[LN] $m');

Future<void> loadConfig() async {
  try {
    final c = jsonDecode(await rootBundle.loadString('assets/config.json'));
    baseUrl = c['baseUrl'];
    apiKey = c['apiKey'];
    defaultPassword = c['defaultPassword'];
    defaultToken = c['defaultToken'];
  } catch (_) {}
}

List<Note> parseNotes(String body) {
  final list = jsonDecode(body) as List;
  return list.map((j) => Note.fromJson(j)).toList();
}

String newId() =>
    'n${DateTime.now().millisecondsSinceEpoch}${Random().nextInt(999)}';

String formatDate(DateTime d) =>
    '${d.year}-${d.month.toString().padLeft(2, '0')}-${d.day.toString().padLeft(2, '0')}';
