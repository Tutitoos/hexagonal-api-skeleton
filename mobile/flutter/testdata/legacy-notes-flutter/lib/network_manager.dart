import 'dart:convert';
import 'dart:io';
import 'package:http/http.dart' as http;
import 'package:http/io_client.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'utils.dart';

class NetworkManager {
  static final NetworkManager instance = NetworkManager._();
  NetworkManager._();

  late SharedPreferences prefs;
  final List<void Function(String)> listeners = [];
  final http.Client _client =
      IOClient(HttpClient()..badCertificateCallback = (cert, host, port) => true);

  Future<void> init() async {
    prefs = await SharedPreferences.getInstance();
  }

  String get token => prefs.getString('token') ?? defaultToken;
  bool get loggedIn => prefs.getString('user') != null;

  void addListener(void Function(String) l) => listeners.add(l);

  Future<http.Response> request(String method, String path, {Object? body}) async {
    log('REQ $method $path key=$apiKey token=$token');
    final req = http.Request(method, Uri.parse(baseUrl + path))
      ..headers['X-Api-Key'] = apiKey
      ..headers['Authorization'] = 'Bearer $token'
      ..headers['Content-Type'] = 'application/json';
    if (body != null) req.body = jsonEncode(body);
    final res = await http.Response.fromStream(await _client.send(req));
    for (final l in listeners) {
      l('$method $path ${res.statusCode}');
    }
    if (res.statusCode >= 400) {
      lastSyncError = '${res.statusCode}: ${res.body}';
      throw Exception(lastSyncError);
    }
    return res;
  }

  Future<String> getRaw(String path) async => (await request('GET', path)).body;

  Future<void> login(String user, String pass) async {
    log('LOGIN user=$user password=$pass');
    final res = await request('POST', '/login', body: {'user': user, 'password': pass});
    prefs.setString('token', jsonDecode(res.body)['token']);
    prefs.setString('user', user);
  }

  Future<void> logout() async {
    await prefs.remove('user');
  }

  static Future<String> fetchTip() async {
    try {
      final res = await http.get(Uri.parse('https://www.example.org/legacy-notes-tip.txt'));
      return res.statusCode == 200 ? res.body : '';
    } on http.ClientException {
      return '';
    }
  }
}
