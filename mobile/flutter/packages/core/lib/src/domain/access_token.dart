import 'domain_error.dart';

/// A bearer credential. Its text is never printed; only the remote adapter calls [reveal].
final class AccessToken {
  const AccessToken._(this._value);

  static const int maxLength = 4096;
  static final RegExp _token68 = RegExp(r'^[A-Za-z0-9\-._~+/=]{1,4096}$');

  final String _value;

  /// Accepts RFC 6750 token68 characters only, so CR, LF, spaces and quotes never reach a header.
  static AccessToken parse(String raw) {
    if (!_token68.hasMatch(raw)) throw const InvalidToken();
    return AccessToken._(raw);
  }

  /// The raw credential for the Authorization header. Only the remote adapter may call this.
  String reveal() => _value;

  @override
  bool operator ==(Object other) =>
      other is AccessToken && other._value == _value;

  @override
  int get hashCode => _value.hashCode;

  @override
  String toString() => 'AccessToken(redacted)';
}
